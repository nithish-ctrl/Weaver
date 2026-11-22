//! Stage 3: commands -> straight moves in *steps*, with planned speeds.
//!
//! Three jobs:
//! 1. **Arcs -> lines** (via `arc.rs`).
//! 2. **mm -> steps**, keeping the position as an integer step count so rounding never
//!    accumulates (10 000 moves of 0.0125 mm each would otherwise drift).
//! 3. **Speed planning.** A motor can't jump from 0 to 50 mm/s instantly — it stalls and
//!    loses steps. So every move gets a trapezoid: accelerate, cruise, decelerate.
//!    Stopping at every corner is safe but slow and leaves marks, so we look ahead and keep
//!    some speed through gentle corners ("junction deviation", GRBL's cornering model).
//!
//! Commands that must happen with the machine standing still (spindle, coolant, dwell, pause)
//! are *barriers*: the moves before them are planned to end at speed 0.

use crate::arc::linearize_arc;
use crate::config::MachineConfig;
use crate::interpreter::{Command, SpindleState};
use crate::{AXES, Vec3};

/// One straight move, ready for the step generator.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedMove {
    /// Signed step count per axis.
    pub steps: [i64; AXES],
    /// Length of the move in mm (after rounding to whole steps).
    pub length_mm: f64,
    /// Direction of travel, length 1.
    pub unit: Vec3,
    /// Acceleration allowed along this direction, mm/s².
    pub accel: f64,
    /// Target cruise speed, mm/s (feed rate, capped by every axis' max rate).
    pub nominal_speed: f64,
    /// Speed when the move starts / ends, mm/s. Set by `plan_speeds`.
    pub entry_speed: f64,
    pub exit_speed: f64,
}

/// What the step generator / protocol layer receives.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Move(PlannedMove),
    Dwell { seconds: f64 },
    Spindle { pwm: u8, reverse: bool },
    Coolant { on: bool },
    Pause { reason: String },
}

pub fn plan(commands: &[Command], cfg: &MachineConfig) -> Vec<Action> {
    let mut p = Planner {
        cfg,
        pos_steps: [0; AXES],
        pos_mm: [0.0; AXES],
        run: Vec::new(),
        junction_limit: Vec::new(),
        out: Vec::new(),
    };

    for cmd in commands {
        match cmd {
            Command::Rapid { to } => p.line(*to, None),
            Command::Linear { to, feed_mm_min } => p.line(*to, Some(*feed_mm_min)),
            Command::Arc { to, center, clockwise, plane, feed_mm_min } => {
                let points =
                    linearize_arc(p.pos_mm, *to, *center, *clockwise, *plane, cfg.arc_tolerance_mm);
                for point in points {
                    p.line(point, Some(*feed_mm_min));
                }
            }
            Command::Dwell { seconds } => p.barrier(Action::Dwell { seconds: *seconds }),
            Command::Spindle { state, rpm } => {
                let pwm = match state {
                    SpindleState::Off => 0,
                    _ => (rpm / cfg.spindle_max_rpm * 255.0).round().clamp(0.0, 255.0) as u8,
                };
                p.barrier(Action::Spindle { pwm, reverse: *state == SpindleState::Ccw });
                if pwm > 0 && cfg.spindle_delay_s > 0.0 {
                    p.barrier(Action::Dwell { seconds: cfg.spindle_delay_s });
                }
            }
            Command::Coolant { on } => p.barrier(Action::Coolant { on: *on }),
            Command::Pause { reason } => p.barrier(Action::Pause { reason: reason.clone() }),
            Command::ProgramEnd => break,
        }
    }
    p.flush_run();
    p.out
}

/// The `'a` says: a Planner borrows the config and must not outlive it.
struct Planner<'a> {
    cfg: &'a MachineConfig,
    /// Where the machine is, in steps. The single source of truth for position.
    pos_steps: [i64; AXES],
    /// Last commanded position in mm (arcs need their exact start point).
    pos_mm: Vec3,
    /// Moves since the last barrier; their speeds get planned together.
    run: Vec<PlannedMove>,
    /// `junction_limit[i]` = the fastest move `i` may be entered at (0 for the first).
    junction_limit: Vec<f64>,
    out: Vec<Action>,
}

impl Planner<'_> {
    fn line(&mut self, to: Vec3, feed_mm_min: Option<f64>) {
        self.pos_mm = to;

        // Round the TARGET to whole steps, then subtract: errors can't pile up.
        let target: [i64; AXES] =
            std::array::from_fn(|a| (to[a] * self.cfg.steps_per_mm[a]).round() as i64);
        let steps: [i64; AXES] = std::array::from_fn(|a| target[a] - self.pos_steps[a]);
        if steps == [0; AXES] {
            return; // too short to move even one step
        }
        self.pos_steps = target;

        let delta: Vec3 = std::array::from_fn(|a| steps[a] as f64 / self.cfg.steps_per_mm[a]);
        let length = norm(delta);
        let unit = delta.map(|d| d / length);

        // The move goes in direction `unit`. Axis `a` moves |unit[a]| mm for every mm of path,
        // so path speed v means axis speed v·|unit[a]|. Keep every axis within its limits.
        let mut max_speed = f64::INFINITY;
        let mut accel = f64::INFINITY;
        for a in 0..AXES {
            if steps[a] != 0 {
                max_speed = max_speed.min(self.cfg.max_rate_mm_min[a] / 60.0 / unit[a].abs());
                accel = accel.min(self.cfg.max_accel_mm_s2[a] / unit[a].abs());
            }
        }
        let nominal = match feed_mm_min {
            Some(f) => (f / 60.0).min(max_speed),
            None => max_speed, // G0: as fast as the machine allows
        };

        let junction = match self.run.last() {
            Some(prev) => junction_speed(prev.unit, unit, prev.accel.min(accel), self.cfg.junction_deviation_mm)
                .min(prev.nominal_speed)
                .min(nominal),
            None => 0.0, // first move after a barrier starts from standstill
        };

        self.junction_limit.push(junction);
        self.run.push(PlannedMove {
            steps,
            length_mm: length,
            unit,
            accel,
            nominal_speed: nominal,
            entry_speed: 0.0,
            exit_speed: 0.0,
        });
    }

    /// Finish the current run (ending at speed 0) and then do `action`.
    fn barrier(&mut self, action: Action) {
        self.flush_run();
        self.out.push(action);
    }

    fn flush_run(&mut self) {
        plan_speeds(&mut self.run, &self.junction_limit);
        self.out.extend(self.run.drain(..).map(Action::Move));
        self.junction_limit.clear();
    }
}

fn norm(v: Vec3) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// GRBL's cornering model. Imagine the tool going round the corner on a small circle whose
/// closest point is `deviation` mm from the sharp corner. Max speed on that circle with
/// centripetal acceleration `accel` is v = sqrt(accel · radius), and the radius follows from
/// the corner angle. Returns mm/s; `f64::INFINITY` for a perfectly straight continuation
/// (the caller caps it with the moves' own speeds).
pub fn junction_speed(prev_unit: Vec3, next_unit: Vec3, accel: f64, deviation: f64) -> f64 {
    if deviation <= 0.0 {
        return 0.0; // exact-stop mode
    }
    // θ = angle between the reversed previous direction and the next direction.
    // Straight on: θ = 180° (cos = -1). Full reversal: θ = 0° (cos = 1).
    let cos_theta = -dot(prev_unit, next_unit);
    if cos_theta > 0.999_999 {
        return 0.0;
    }
    if cos_theta < -0.999_999 {
        return f64::INFINITY;
    }
    let sin_half = (0.5 * (1.0 - cos_theta)).sqrt(); // half-angle identity
    let radius = deviation * sin_half / (1.0 - sin_half);
    (accel * radius).sqrt()
}

/// Look-ahead. `junction_limit[i]` caps the entry speed of move `i`. Afterwards every move
/// satisfies  exit² ≤ entry² + 2·a·L  and  entry² ≤ exit² + 2·a·L  (reachable both ways),
/// and the last move ends at 0.
pub fn plan_speeds(moves: &mut [PlannedMove], junction_limit: &[f64]) {
    let n = moves.len();
    if n == 0 {
        return;
    }
    // v[i] = speed at the start of move i; v[n] = speed at the very end (0).
    let mut v = vec![0.0; n + 1];
    v[1..n].copy_from_slice(&junction_limit[1..n]);

    // Backward pass: from every junction we must be able to brake in time for the next one.
    for i in (0..n).rev() {
        let m = &moves[i];
        v[i] = v[i].min((v[i + 1].powi(2) + 2.0 * m.accel * m.length_mm).sqrt());
    }
    // Forward pass: we can only speed up as fast as the acceleration allows.
    for i in 0..n {
        let m = &moves[i];
        v[i + 1] = v[i + 1].min((v[i].powi(2) + 2.0 * m.accel * m.length_mm).sqrt());
    }

    for (i, m) in moves.iter_mut().enumerate() {
        m.entry_speed = v[i];
        m.exit_speed = v[i + 1];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interpreter::interpret_program;
    use crate::parser::parse_program;

    fn plan_src(src: &str, cfg: &MachineConfig) -> Vec<Action> {
        plan(&interpret_program(&parse_program(src).unwrap()).unwrap(), cfg)
    }

    fn moves(actions: &[Action]) -> Vec<PlannedMove> {
        actions
            .iter()
            .filter_map(|a| match a {
                Action::Move(m) => Some(m.clone()),
                _ => None,
            })
            .collect()
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn single_move_in_steps_starts_and_ends_at_rest() {
        let ms = moves(&plan_src("G1 X10 F600", &MachineConfig::default()));
        assert_eq!(ms.len(), 1);
        assert_eq!(ms[0].steps, [800, 0, 0]); // 10 mm * 80 steps/mm
        assert!(approx(ms[0].nominal_speed, 10.0)); // 600 mm/min = 10 mm/s
        assert_eq!(ms[0].entry_speed, 0.0);
        assert_eq!(ms[0].exit_speed, 0.0);
    }

    #[test]
    fn rapid_uses_axis_max_rate() {
        let ms = moves(&plan_src("G0 X10", &MachineConfig::default()));
        assert!(approx(ms[0].nominal_speed, 50.0)); // 3000 mm/min
    }

    #[test]
    fn diagonal_rapid_is_limited_per_axis() {
        // Each axis may do 50 mm/s, so a 45° move may go 50·√2 along the path.
        let ms = moves(&plan_src("G0 X10 Y10", &MachineConfig::default()));
        assert!(approx(ms[0].nominal_speed, 50.0 * 2f64.sqrt()));
    }

    #[test]
    fn feed_is_capped_by_slow_axis() {
        let ms = moves(&plan_src("G1 Z10 F6000", &MachineConfig::default()));
        assert!(approx(ms[0].nominal_speed, 10.0)); // Z max 600 mm/min
        assert!(approx(ms[0].accel, 100.0)); // Z accel limit
    }

    #[test]
    fn position_is_tracked_in_steps_without_drift() {
        // 1000 moves of 0.0123 mm: each alone rounds to 1 step (0.0125 mm), but the total
        // must still be round(12.3 * 80) = 984 steps, not 1000.
        let mut src = String::from("G91 G1 F600\n");
        for _ in 0..1000 {
            src.push_str("X0.0123\n");
        }
        let total: i64 = moves(&plan_src(&src, &MachineConfig::default())).iter().map(|m| m.steps[0]).sum();
        assert_eq!(total, 984);
    }

    #[test]
    fn straight_continuation_keeps_speed() {
        let ms = moves(&plan_src("G1 X10 F600\nX20", &MachineConfig::default()));
        assert!(approx(ms[0].exit_speed, 10.0));
        assert!(approx(ms[1].entry_speed, 10.0));
        assert_eq!(ms[1].exit_speed, 0.0);
    }

    #[test]
    fn right_angle_corner_slows_down_but_not_to_zero() {
        let ms = moves(&plan_src("G1 X10 F600\nY10", &MachineConfig::default()));
        // v = sqrt(a · d · sin(θ/2) / (1 − sin(θ/2))), θ = 90°
        let s: f64 = (0.5f64).sqrt();
        let expected = (500.0 * 0.02 * s / (1.0 - s)).sqrt();
        assert!(approx(ms[0].exit_speed, expected), "{} vs {expected}", ms[0].exit_speed);
        assert!(ms[0].exit_speed > 0.0 && ms[0].exit_speed < 10.0);
    }

    #[test]
    fn reversal_stops() {
        let ms = moves(&plan_src("G1 X10 F600\nX0", &MachineConfig::default()));
        assert_eq!(ms[0].exit_speed, 0.0);
    }

    #[test]
    fn exact_stop_mode() {
        let cfg = MachineConfig { junction_deviation_mm: 0.0, ..MachineConfig::default() };
        let ms = moves(&plan_src("G1 X10 F600\nX20", &cfg));
        assert_eq!(ms[0].exit_speed, 0.0);
    }

    #[test]
    fn spindle_change_is_a_barrier() {
        let actions = plan_src("G1 X10 F600\nM3 S2000\nX20", &MachineConfig::default());
        // 2000 of 10 000 rpm = 20 % of 255
        assert!(matches!(actions[1], Action::Spindle { pwm: 51, reverse: false }));
        let ms = moves(&actions);
        assert_eq!(ms[0].exit_speed, 0.0);
        assert_eq!(ms[1].entry_speed, 0.0);
    }

    #[test]
    fn speeds_are_always_reachable() {
        // A zig-zag of short moves: lots of junctions, little room to accelerate.
        let mut src = String::from("G1 F3000\n");
        for i in 0..50 {
            src.push_str(&format!("X{} Y{}\n", i as f64 * 0.3, (i % 2) as f64 * 0.2));
        }
        for m in moves(&plan_src(&src, &MachineConfig::default())) {
            let reach = 2.0 * m.accel * m.length_mm + 1e-9;
            assert!(m.exit_speed.powi(2) <= m.entry_speed.powi(2) + reach);
            assert!(m.entry_speed.powi(2) <= m.exit_speed.powi(2) + reach);
            assert!(m.entry_speed <= m.nominal_speed + 1e-9);
            assert!(m.exit_speed <= m.nominal_speed + 1e-9);
        }
    }

    #[test]
    fn junction_speed_formula() {
        assert_eq!(junction_speed([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 500.0, 0.02), 0.0);
        assert_eq!(junction_speed([1.0, 0.0, 0.0], [1.0, 0.0, 0.0], 500.0, 0.02), f64::INFINITY);
        assert_eq!(junction_speed([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 500.0, 0.0), 0.0);
    }
}
