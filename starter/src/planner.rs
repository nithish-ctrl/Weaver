//! Stage 3: commands -> straight moves in *steps*, with planned speeds.             DAY 4
//!
//! Three jobs:
//! 1. **Arcs -> lines** (call `linearize_arc`).
//! 2. **mm -> steps**, keeping the position as an INTEGER step count so rounding never
//!    accumulates. (Round the *target* to steps, then subtract the current step position.)
//! 3. **Speed planning.** Motors can't change speed instantly — they stall and lose steps.
//!    Each move gets entry / cruise / exit speeds that the acceleration can actually achieve.
//!
//! Spindle, coolant, dwell and pause are *barriers*: the moves before them must end at speed 0.
//!
//! YOUR TASK: `plan`, `junction_speed`, `plan_speeds`.   Run: `cargo test planner`
//! Short on time? Make every junction speed 0 (exact stop) first, get everything working
//! end-to-end, and come back for junction deviation later.

use crate::arc::linearize_arc;
use crate::config::MachineConfig;
use crate::interpreter::{Command, SpindleState};
use crate::{AXES, Vec3};

/// One straight move, ready for the step generator.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedMove {
    /// Signed step count per axis.
    pub steps: [i64; AXES],
    /// Length of the move in mm (computed from the rounded steps).
    pub length_mm: f64,
    /// Direction of travel, length 1.
    pub unit: Vec3,
    /// Acceleration allowed along this direction, mm/s².
    pub accel: f64,
    /// Target cruise speed, mm/s.
    pub nominal_speed: f64,
    /// Speed at the start / end of the move, mm/s. Filled in by `plan_speeds`.
    pub entry_speed: f64,
    pub exit_speed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Move(PlannedMove),
    Dwell { seconds: f64 },
    Spindle { pwm: u8, reverse: bool },
    Coolant { on: bool },
    Pause { reason: String },
}

/// Turn commands into actions.
///
/// Keep some state while walking through the commands (a small private struct is nice):
///   - current position in steps `[i64; AXES]` and in mm (arcs need their exact start)
///   - the current "run": moves since the last barrier + each one's max entry speed
///   - the output `Vec<Action>`
///
/// For each straight line to `to` (mm), with `feed: Option<f64>` (None = rapid):
///   1. target_steps[a] = round(to[a] · steps_per_mm[a]);  steps = target − current. All 0? skip.
///   2. delta_mm[a] = steps[a] / steps_per_mm[a];  length = |delta|;  unit = delta / length
///   3. For every axis that moves: path speed v makes axis `a` go v·|unit[a]|. So
///        max_speed = min over moving axes of  (max_rate_mm_min[a] / 60) / |unit[a]|
///        accel     = min over moving axes of  max_accel_mm_s2[a]      / |unit[a]|
///      nominal = min(feed/60, max_speed) for feed moves; max_speed for rapids.
///   4. Entry-speed limit: 0 for the first move of a run; otherwise
///      `junction_speed(prev.unit, unit, min(prev.accel, accel), deviation)`, capped by
///      both moves' nominal speeds.
/// Barriers (Dwell/Spindle/Coolant/Pause): plan the current run with `plan_speeds`, push its
/// moves to the output, then push the barrier action.
/// Spindle PWM = round(rpm / spindle_max_rpm · 255) clamped to 0..=255; Off -> 0;
///   reverse = (state == Ccw). If it turned ON and `spindle_delay_s > 0`, add a Dwell after it.
/// `ProgramEnd`: stop reading commands. At the end, flush the last run.
pub fn plan(commands: &[Command], cfg: &MachineConfig) -> Vec<Action> {
    todo!("Day 4: walk the commands, build runs of moves, plan them")
}

/// GRBL's cornering speed (mm/s) between two directions. Returns `f64::INFINITY` when the
/// path goes straight on (the caller caps it), 0 for a full reversal or when `deviation` is 0.
///
/// ```text
///   cosθ = −(prev_unit · next_unit)              (dot product; note the minus sign)
///   cosθ >  0.999999  -> 0            (reversal)
///   cosθ < −0.999999  -> INFINITY     (straight)
///   sin(θ/2) = sqrt((1 − cosθ) / 2)
///   v = sqrt( accel · deviation · sin(θ/2) / (1 − sin(θ/2)) )
/// ```
/// The guide derives this — it's a circle of radius R touching both lines, `deviation` mm
/// from the corner, driven at the speed where centripetal acceleration v²/R = accel.
pub fn junction_speed(prev_unit: Vec3, next_unit: Vec3, accel: f64, deviation: f64) -> f64 {
    todo!("Day 4")
}

/// Look-ahead. `junction_limit[i]` = max entry speed of move i (junction_limit[0] is 0).
///
/// Use an array `v` of n+1 speeds: v[i] = speed at the start of move i, v[n] = 0 (the end).
///   v[0] = 0; v[1..n] = junction limits.
///   Backward pass (i = n−1 down to 0): v[i] = min(v[i], sqrt(v[i+1]² + 2·a_i·L_i))
///       "I must be able to brake from v[i] to v[i+1] within this move."
///   Forward pass (i = 0 up to n−1):    v[i+1] = min(v[i+1], sqrt(v[i]² + 2·a_i·L_i))
///       "I can't accelerate from v[i] to more than this within this move."
///   Then entry_speed = v[i], exit_speed = v[i+1].
/// Careful with n == 0!
pub fn plan_speeds(moves: &mut [PlannedMove], junction_limit: &[f64]) {
    todo!("Day 4")
}

// ======================= TESTS: this is the specification. Make them pass! =======================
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
