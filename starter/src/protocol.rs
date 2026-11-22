//! Stage 5: the wire protocol between the PC (brain) and the MCU (muscle).            DAY 5
//!
//! Plain ASCII lines. The MCU answers each line with `ok` once queued (or `err <reason>`).
//! The PC waits for that `ok` before sending the next line -> the MCU can never be flooded.
//!
//! ```text
//!   L dx dy dz us   queue a segment: signed steps per axis spread evenly over `us` microseconds
//!   E 0|1           queue: stepper drivers off / on
//!   P pwm dir       queue: spindle PWM 0..255, dir 0 = CW (M3), 1 = CCW (M4)
//!   C 0|1           queue: coolant off / on
//!   F               flush: MCU says `ok` only after everything queued has finished
//! ```
//!
//! YOUR TASK: `Op::to_line`, `actions_to_ops`.   Run: `cargo test protocol`

use crate::config::MachineConfig;
use crate::planner::Action;
use crate::segments::{dwell_segments, segment_move, Segment};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Enable(bool),
    Segment(Segment),
    Spindle { pwm: u8, reverse: bool },
    Coolant(bool),
    Flush,
    /// Host-side only: wait for the operator. Always sent right after a Flush.
    Pause(String),
}

impl Op {
    /// The exact line to send (no trailing newline), or `None` for host-only ops.
    /// e.g. `Op::Segment(Segment { steps: [12, -3, 0], duration_us: 10_000 })` -> "L 12 -3 0 10000"
    /// Hint: `format!`, and `true as u8` is 1.
    pub fn to_line(&self) -> Option<String> {
        todo!("Day 5")
    }
}

/// Planner actions -> ops.
/// - Start with `Op::Enable(true)`.
/// - Move -> `segment_move(m, cfg.segment_ms / 1000.0)`, each as `Op::Segment`
///   (`ops.extend(segs.into_iter().map(Op::Segment))` — an enum variant is a function!)
/// - Dwell -> `dwell_segments`; Spindle/Coolant -> the matching op
/// - Pause -> `Op::Flush` THEN `Op::Pause(reason)` (wait for the machine to stop before asking)
/// - Always end with: spindle off (pwm 0), coolant off, `Op::Flush` — even if the program forgot.
pub fn actions_to_ops(actions: &[Action], cfg: &MachineConfig) -> Vec<Op> {
    todo!("Day 5")
}

// ======================= TESTS: this is the specification. Make them pass! =======================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_format() {
        let seg = Segment { steps: [12, -3, 0], duration_us: 10_000 };
        assert_eq!(Op::Segment(seg).to_line().unwrap(), "L 12 -3 0 10000");
        assert_eq!(Op::Enable(true).to_line().unwrap(), "E 1");
        assert_eq!(Op::Spindle { pwm: 128, reverse: true }.to_line().unwrap(), "P 128 1");
        assert_eq!(Op::Coolant(false).to_line().unwrap(), "C 0");
        assert_eq!(Op::Flush.to_line().unwrap(), "F");
        assert_eq!(Op::Pause("x".into()).to_line(), None);
    }

    #[test]
    fn program_is_wrapped_in_enable_and_shutdown() {
        let ops = actions_to_ops(&[], &MachineConfig::default());
        assert_eq!(ops.first(), Some(&Op::Enable(true)));
        assert_eq!(ops.last(), Some(&Op::Flush));
        assert!(ops.contains(&Op::Spindle { pwm: 0, reverse: false }));
    }

    #[test]
    fn pause_flushes_first() {
        let ops = actions_to_ops(&[Action::Pause { reason: "M0".into() }], &MachineConfig::default());
        assert_eq!(ops[1], Op::Flush);
        assert_eq!(ops[2], Op::Pause("M0".into()));
    }
}
