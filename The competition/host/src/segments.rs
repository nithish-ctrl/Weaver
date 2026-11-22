//! Stage 4: a planned move -> short time slices ("segments") the MCU can execute.
//!
//! Instead of telling the MCU the exact time of every single step (way too much data), we
//! chop each move's trapezoid speed profile into slices of ~10 ms. Inside one slice the step
//! rate is constant, so a slice is just "N_x, N_y, N_z steps spread evenly over T µs".
//! A staircase of constant-rate slices approximates the smooth ramp — the same trick GRBL
//! uses internally.
//!
//! ```text
//!  speed
//!    ▲      ┌──────────────────┐          real profile: ramps
//!    │    ┌─┘                  └─┐        our segments: little constant-speed stairs
//!    │  ┌─┘                      └─┐
//!    │┌─┘                          └─┐
//!    └──────────────────────────────────▶ time
//!       accel        cruise         decel
//! ```

use crate::planner::PlannedMove;
use crate::AXES;

/// "Move these many steps on each axis, evenly spread, over this many microseconds."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub steps: [i32; AXES],
    pub duration_us: u32,
}

/// A trapezoidal (or triangular) speed profile for one move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    pub length: f64,
    pub accel: f64,
    pub v_entry: f64,
    pub v_cruise: f64,
    pub v_exit: f64,
    pub d_accel: f64,
    pub d_cruise: f64,
    pub t_accel: f64,
    pub t_cruise: f64,
    pub t_decel: f64,
}

impl Profile {
    /// Uses the kinematics equation  v² = v0² + 2·a·d  everywhere.
    pub fn new(length: f64, v_entry: f64, v_nominal: f64, v_exit: f64, accel: f64) -> Profile {
        let mut v_cruise = v_nominal.max(v_entry).max(v_exit);
        let mut d_accel = (v_cruise.powi(2) - v_entry.powi(2)) / (2.0 * accel);
        let mut d_decel = (v_cruise.powi(2) - v_exit.powi(2)) / (2.0 * accel);

        if d_accel + d_decel > length {
            // Too short to reach full speed: triangle. Peak speed where the accel and decel
            // ramps meet:  (vp² − v0²)/2a + (vp² − v1²)/2a = L
            v_cruise = ((2.0 * accel * length + v_entry.powi(2) + v_exit.powi(2)) / 2.0)
                .sqrt()
                .max(v_entry)
                .max(v_exit);
            d_accel = ((v_cruise.powi(2) - v_entry.powi(2)) / (2.0 * accel)).clamp(0.0, length);
            d_decel = length - d_accel;
        }
        let d_cruise = (length - d_accel - d_decel).max(0.0);

        Profile {
            length,
            accel,
            v_entry,
            v_cruise,
            v_exit,
            d_accel,
            d_cruise,
            t_accel: (v_cruise - v_entry) / accel,
            t_cruise: if v_cruise > 0.0 { d_cruise / v_cruise } else { 0.0 },
            t_decel: (v_cruise - v_exit) / accel,
        }
    }

    pub fn total_time(&self) -> f64 {
        self.t_accel + self.t_cruise + self.t_decel
    }

    /// Distance travelled after `t` seconds.
    pub fn distance_at(&self, t: f64) -> f64 {
        let a = self.accel;
        if t <= 0.0 {
            0.0
        } else if t < self.t_accel {
            self.v_entry * t + 0.5 * a * t * t
        } else if t < self.t_accel + self.t_cruise {
            self.d_accel + self.v_cruise * (t - self.t_accel)
        } else if t < self.total_time() {
            let td = t - self.t_accel - self.t_cruise;
            self.d_accel + self.d_cruise + self.v_cruise * td - 0.5 * a * td * td
        } else {
            self.length
        }
    }
}

/// Chop one move into segments of (at most) `segment_s` seconds.
/// The step counts always add up exactly to `m.steps`.
pub fn segment_move(m: &PlannedMove, segment_s: f64) -> Vec<Segment> {
    let profile = Profile::new(m.length_mm, m.entry_speed, m.nominal_speed, m.exit_speed, m.accel);
    let total = profile.total_time();
    let n = ((total / segment_s).ceil() as usize).max(1);

    let mut out = Vec::with_capacity(n);
    let mut done_steps = [0i64; AXES];
    let mut done_us: u64 = 0;

    for k in 1..=n {
        let t = total * k as f64 / n as f64;
        let frac = if k == n { 1.0 } else { (profile.distance_at(t) / m.length_mm).clamp(0.0, 1.0) };

        // Same trick as positions in the planner: round the cumulative TARGET, then subtract.
        let mut steps = [0i32; AXES];
        for a in 0..AXES {
            let target = (frac * m.steps[a] as f64).round() as i64;
            steps[a] = (target - done_steps[a]) as i32;
            done_steps[a] = target;
        }
        let t_us = (t * 1e6).round() as u64;
        let duration_us = (t_us - done_us).max(1) as u32;
        done_us = t_us;

        out.push(Segment { steps, duration_us });
    }
    out
}

/// A dwell is a segment with no steps. Long dwells are split into 0.5 s pieces so the MCU's
/// queue never holds one huge item (keeps "ok" replies flowing and aborts responsive).
pub fn dwell_segments(seconds: f64) -> Vec<Segment> {
    const CHUNK_US: u64 = 500_000;
    let mut left = (seconds * 1e6).round() as u64;
    let mut out = Vec::new();
    while left > 0 {
        let d = left.min(CHUNK_US);
        out.push(Segment { steps: [0; AXES], duration_us: d as u32 });
        left -= d;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mv(steps: [i64; 3], length: f64, entry: f64, nominal: f64, exit: f64, accel: f64) -> PlannedMove {
        PlannedMove {
            steps,
            length_mm: length,
            unit: [1.0, 0.0, 0.0],
            accel,
            nominal_speed: nominal,
            entry_speed: entry,
            exit_speed: exit,
        }
    }

    #[test]
    fn trapezoid_times() {
        // 10 mm, 0 -> 10 mm/s -> 0, a = 100 mm/s²:
        // accel 0.1 s over 0.5 mm, decel the same, cruise 9 mm at 10 mm/s = 0.9 s.
        let p = Profile::new(10.0, 0.0, 10.0, 0.0, 100.0);
        assert!((p.t_accel - 0.1).abs() < 1e-12);
        assert!((p.t_cruise - 0.9).abs() < 1e-12);
        assert!((p.total_time() - 1.1).abs() < 1e-12);
        assert!((p.distance_at(0.1) - 0.5).abs() < 1e-12);
        assert!((p.distance_at(1.1) - 10.0).abs() < 1e-12);
    }

    #[test]
    fn triangle_when_too_short() {
        // 1 mm can't reach 100 mm/s with a = 100: peak = sqrt(a·L) = 10 mm/s, 0.1 s up + 0.1 s down.
        let p = Profile::new(1.0, 0.0, 100.0, 0.0, 100.0);
        assert!((p.v_cruise - 10.0).abs() < 1e-9);
        assert!((p.total_time() - 0.2).abs() < 1e-9);
        assert!(p.d_cruise.abs() < 1e-12);
    }

    #[test]
    fn distance_is_monotonic() {
        let p = Profile::new(7.0, 2.0, 30.0, 5.0, 250.0);
        let mut prev = 0.0;
        for i in 0..=1000 {
            let d = p.distance_at(p.total_time() * i as f64 / 1000.0);
            assert!(d >= prev - 1e-12);
            prev = d;
        }
        assert!((prev - 7.0).abs() < 1e-9);
    }

    #[test]
    fn segments_add_up_exactly() {
        let m = mv([800, -333, 7], 10.0, 0.0, 10.0, 0.0, 100.0);
        let segs = segment_move(&m, 0.010);
        let sum: [i64; 3] = std::array::from_fn(|a| segs.iter().map(|s| s.steps[a] as i64).sum());
        assert_eq!(sum, [800, -333, 7]);
        let total_us: u64 = segs.iter().map(|s| s.duration_us as u64).sum();
        assert!((total_us as i64 - 1_100_000).abs() <= 1);
        assert!(segs.iter().all(|s| s.duration_us <= 10_000));
    }

    #[test]
    fn segments_never_reverse_direction() {
        let m = mv([-500, 250, 0], 6.25, 3.0, 20.0, 1.0, 300.0);
        for s in segment_move(&m, 0.005) {
            assert!(s.steps[0] <= 0 && s.steps[1] >= 0);
        }
    }

    #[test]
    fn step_rate_ramps_up_then_down() {
        let segs = segment_move(&mv([8000, 0, 0], 100.0, 0.0, 50.0, 0.0, 500.0), 0.010);
        let rate = |s: &Segment| s.steps[0] as f64 / s.duration_us as f64;
        let peak = segs.iter().map(rate).fold(0.0, f64::max);
        assert!(rate(&segs[0]) < peak / 4.0);
        assert!(rate(segs.last().unwrap()) < peak / 4.0);
        // 50 mm/s * 80 steps/mm = 4000 steps/s = 0.004 steps/µs (±1 step of rounding per slice)
        assert!(peak <= 0.004 * 1.05);
    }

    #[test]
    fn dwell_is_split() {
        let segs = dwell_segments(1.2);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs.iter().map(|s| s.duration_us).sum::<u32>(), 1_200_000);
        assert!(segs.iter().all(|s| s.steps == [0, 0, 0]));
        assert!(dwell_segments(0.0).is_empty());
    }
}
