//! A PC copy of the step-pulse loop that runs on the microcontroller (firmware/cnc_mcu.ino).
//!
//! Debugging timing code on a microcontroller means oscilloscopes and guesswork. Debugging it
//! here means `cargo test`. Keep this file and the firmware in sync: same algorithm, line by line.
//!
//! Two Bresenham-style tricks, both using only integer maths (cheap on an 8-bit MCU):
//! 1. **Which axes step at each tick** — the axis with the most steps ("dominant") steps every
//!    tick; every other axis adds its step count to an accumulator and steps when it overflows.
//! 2. **When each tick happens** — `duration / total` usually doesn't divide evenly, so we
//!    carry the remainder the same way. Tick k lands at exactly floor(k · duration / total).

use crate::segments::Segment;
use crate::AXES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepEvent {
    /// Microseconds since the segment started.
    pub time_us: u64,
    /// -1, 0 or +1 per axis.
    pub pulses: [i8; AXES],
}

pub fn run_segment(seg: &Segment) -> Vec<StepEvent> {
    let abs: [u64; AXES] = seg.steps.map(|s| s.unsigned_abs() as u64);
    let total = abs.iter().copied().max().unwrap_or(0);
    let mut events = Vec::with_capacity(total as usize);
    if total == 0 {
        return events; // a pure wait (dwell)
    }

    let duration = seg.duration_us as u64;
    let interval = duration / total;
    let remainder = duration % total;
    let mut remainder_acc = 0;
    let mut t = 0;

    // Starting at total/2 centres the steps of the minor axes (nicer lines).
    let mut acc = [total / 2; AXES];

    for _ in 0..total {
        // --- when ---
        t += interval;
        remainder_acc += remainder;
        if remainder_acc >= total {
            remainder_acc -= total;
            t += 1;
        }
        // --- which axes ---
        let mut pulses = [0i8; AXES];
        for a in 0..AXES {
            acc[a] += abs[a];
            if acc[a] >= total {
                acc[a] -= total;
                pulses[a] = if seg.steps[a] >= 0 { 1 } else { -1 };
            }
        }
        events.push(StepEvent { time_us: t, pulses });
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(events: &[StepEvent]) -> [i32; AXES] {
        let mut c = [0; AXES];
        for e in events {
            for a in 0..AXES {
                c[a] += e.pulses[a] as i32;
            }
        }
        c
    }

    #[test]
    fn exact_step_counts() {
        let seg = Segment { steps: [37, -12, 5], duration_us: 10_000 };
        assert_eq!(count(&run_segment(&seg)), [37, -12, 5]);
    }

    #[test]
    fn last_tick_lands_exactly_on_the_duration() {
        let seg = Segment { steps: [7, 3, 0], duration_us: 10_000 }; // 10000/7 isn't whole
        let ev = run_segment(&seg);
        assert_eq!(ev.last().unwrap().time_us, 10_000);
        for (k, e) in ev.iter().enumerate() {
            assert_eq!(e.time_us, (k as u64 + 1) * 10_000 / 7);
        }
    }

    #[test]
    fn minor_axis_steps_are_spread_evenly() {
        let ev = run_segment(&Segment { steps: [10, 5, 0], duration_us: 1000 });
        let y_ticks: Vec<usize> =
            ev.iter().enumerate().filter(|(_, e)| e.pulses[1] != 0).map(|(i, _)| i).collect();
        assert_eq!(y_ticks, vec![0, 2, 4, 6, 8]); // every other tick
    }

    #[test]
    fn dwell_has_no_steps() {
        assert!(run_segment(&Segment { steps: [0, 0, 0], duration_us: 5000 }).is_empty());
    }
}
