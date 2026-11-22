//! Stage 5: the wire protocol between this program (the "brain") and the MCU (the "muscle").
//!
//! Plain ASCII lines, one command each. The MCU answers every line with `ok` once it has
//! queued it (or `err <reason>`). We wait for that `ok` before sending the next line, so we can
//! never overflow the MCU's small buffers — simple, robust flow control.
//!
//! ```text
//!   L dx dy dz us   queue a segment: signed steps per axis spread evenly over `us` microseconds
//!   E 0|1           queue: stepper drivers off / on
//!   P pwm dir       queue: spindle PWM 0..255, dir 0 = CW (M3), 1 = CCW (M4)
//!   C 0|1           queue: coolant off / on
//!   F               flush: MCU says `ok` only after everything queued has finished
//! ```
//! ASCII instead of binary: ~3x more bytes, but you can type commands into the Arduino serial
//! monitor and *read* what's going on. For a first controller, debuggability wins.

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
    /// Host-side only: wait for the operator. Always preceded by a Flush.
    Pause(String),
}

impl Op {
    /// The line to send, or `None` for host-only ops.
    pub fn to_line(&self) -> Option<String> {
        match self {
            Op::Enable(on) => Some(format!("E {}", *on as u8)),
            Op::Segment(s) => {
                Some(format!("L {} {} {} {}", s.steps[0], s.steps[1], s.steps[2], s.duration_us))
            }
            Op::Spindle { pwm, reverse } => Some(format!("P {} {}", pwm, *reverse as u8)),
            Op::Coolant(on) => Some(format!("C {}", *on as u8)),
            Op::Flush => Some("F".to_string()),
            Op::Pause(_) => None,
        }
    }
}

/// Planner actions -> the exact list of ops to send. Always starts by enabling the drivers and
/// always ends with spindle off, coolant off and a flush, even if the program forgot M5/M9/M30.
pub fn actions_to_ops(actions: &[Action], cfg: &MachineConfig) -> Vec<Op> {
    let segment_s = cfg.segment_ms / 1000.0;
    let mut ops = vec![Op::Enable(true)];
    for action in actions {
        match action {
            Action::Move(m) => ops.extend(segment_move(m, segment_s).into_iter().map(Op::Segment)),
            Action::Dwell { seconds } => {
                ops.extend(dwell_segments(*seconds).into_iter().map(Op::Segment))
            }
            Action::Spindle { pwm, reverse } => ops.push(Op::Spindle { pwm: *pwm, reverse: *reverse }),
            Action::Coolant { on } => ops.push(Op::Coolant(*on)),
            Action::Pause { reason } => {
                ops.push(Op::Flush);
                ops.push(Op::Pause(reason.clone()));
            }
        }
    }
    ops.push(Op::Spindle { pwm: 0, reverse: false });
    ops.push(Op::Coolant(false));
    ops.push(Op::Flush);
    ops
}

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
