//! A PC copy of the step loop that will run on the microcontroller.                   DAY 5
//!
//! Debugging timing on an MCU = oscilloscope + guesswork. Debugging it here = `cargo test`.
//! Write this FIRST, get it green, then translate it line by line into the firmware.
//!
//! YOUR TASK: `run_segment`.   Run: `cargo test dda`

use crate::segments::Segment;
use crate::AXES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepEvent {
    /// Microseconds since the segment started.
    pub time_us: u64,
    /// -1, 0 or +1 per axis.
    pub pulses: [i8; AXES],
}

/// Generate the step events for one segment, using only integer maths (cheap on an MCU).
///
/// `total` = the largest |steps| of any axis (the "dominant" axis). There are `total` ticks.
///
/// WHICH axes step at a tick (Bresenham / DDA):
///   each axis keeps an accumulator starting at total/2. Every tick: acc += |steps[a]|;
///   if acc >= total { acc -= total; this axis steps (sign = sign of steps[a]) }.
///   The dominant axis therefore steps on every tick; the others are spread evenly.
///
/// WHEN each tick happens: tick k should be at floor(k · duration / total) µs. Without
/// multiplying or dividing per tick: interval = duration / total, remainder = duration % total.
///   Every tick: t += interval; rem_acc += remainder; if rem_acc >= total { rem_acc -= total; t += 1 }
///   (Same trick as above — Bresenham for time!)
///
/// No steps at all (a dwell)? Return an empty Vec.
pub fn run_segment(seg: &Segment) -> Vec<StepEvent> {
    todo!("Day 5: Bresenham in space and in time")
}

// ======================= TESTS: this is the specification. Make them pass! =======================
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
