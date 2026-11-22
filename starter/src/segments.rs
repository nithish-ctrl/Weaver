//! Stage 4: a planned move -> short time slices ("segments") for the MCU.            DAY 4
//!
//! We chop each move's trapezoid speed profile into ~10 ms slices. Inside one slice the step
//! rate is constant, so a slice is just "N_x, N_y, N_z steps spread evenly over T µs".
//!
//! ```text
//!  speed
//!    ▲      ┌──────────────────┐          real profile: ramps
//!    │    ┌─┘                  └─┐        segments: little constant-speed stairs
//!    │  ┌─┘                      └─┐
//!    │┌─┘                          └─┐
//!    └──────────────────────────────────▶ time
//!       accel        cruise         decel
//! ```
//!
//! YOUR TASK: everything marked todo.   Run: `cargo test segments`

use crate::planner::PlannedMove;
use crate::AXES;

/// "Move these many steps on each axis, evenly spread, over this many microseconds."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub steps: [i32; AXES],
    pub duration_us: u32,
}

/// A trapezoidal (or triangular) speed profile for one move. Units: mm, mm/s, mm/s², s.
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
    /// Everything follows from  v² = v0² + 2·a·d  and  v = v0 + a·t.
    ///  1. Try to cruise at v_nominal: d_accel = (vc² − v_entry²)/2a, d_decel = (vc² − v_exit²)/2a
    ///  2. If d_accel + d_decel > length: no room — it's a TRIANGLE. Find the peak speed vp
    ///     where the two ramps meet: (vp² − v0²)/2a + (vp² − v1²)/2a = L. Solve for vp.
    ///  3. d_cruise = what's left; times: t_accel = (vc − v0)/a, t_cruise = d_cruise/vc,
    ///     t_decel = (vc − v1)/a.
    /// Guard against tiny negative values from floating-point noise (`.max(0.0)`).
    pub fn new(length: f64, v_entry: f64, v_nominal: f64, v_exit: f64, accel: f64) -> Profile {
        todo!("Day 4: trapezoid maths")
    }

    pub fn total_time(&self) -> f64 {
        todo!("Day 4")
    }

    /// Distance travelled after `t` seconds: four cases (before start, accelerating,
    /// cruising, decelerating) and `length` after the end.
    pub fn distance_at(&self, t: f64) -> f64 {
        todo!("Day 4")
    }
}

/// Chop one move into `n = ceil(total_time / segment_s)` equal-time slices (at least 1).
/// For slice k (1..=n) at time t_k:
///   frac = distance_at(t_k) / length   (use exactly 1.0 for the last slice)
///   cumulative steps for axis a = round(frac · m.steps[a]);  slice steps = cumulative − previous
///   cumulative µs = round(t_k · 1e6);   slice duration = cumulative − previous (at least 1)
/// Rounding the CUMULATIVE value and subtracting means the totals are always exact.
pub fn segment_move(m: &PlannedMove, segment_s: f64) -> Vec<Segment> {
    todo!("Day 4: profile -> slices")
}

/// A dwell = segments with zero steps. Split into pieces of at most 0.5 s (500 000 µs) so the
/// MCU queue never holds one huge item. 0 seconds -> empty Vec.
pub fn dwell_segments(seconds: f64) -> Vec<Segment> {
    todo!("Day 4")
}

// ======================= TESTS: this is the specification. Make them pass! =======================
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
