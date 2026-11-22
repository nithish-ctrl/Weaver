//! Stage 6: where the ops go.                                                      DAY 5-6
//!
//! The `Backend` trait is the key design decision: everything above it is pure, testable Rust.
//! * `SimBackend`    — pretends to be the MCU, draws an SVG, checks safety. (Mostly given.)
//! * `PrintBackend`  — writes protocol lines to any `Write` (stdout, a file, a Vec in tests).
//! * `SerialBackend` — the real thing: USB-serial to the microcontroller.
//!
//! YOUR TASK: the todo!()s.   Run: `cargo test backend`

use crate::config::MachineConfig;
use crate::protocol::Op;
use crate::{AXES, Vec3};
use std::fmt;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum BackendError {
    Io(io::Error),
    Serial(serialport::Error),
    /// The MCU said `err ...`, `aborted`, or restarted.
    Mcu(String),
    Timeout(String),
    /// We refused to do something dangerous.
    Safety(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackendError::Io(e) => write!(f, "I/O error: {e}"),
            BackendError::Serial(e) => write!(f, "serial port error: {e}"),
            BackendError::Mcu(m) => write!(f, "microcontroller: {m}"),
            BackendError::Timeout(m) => write!(f, "timeout: {m}"),
            BackendError::Safety(m) => write!(f, "safety check failed: {m}"),
        }
    }
}

impl std::error::Error for BackendError {}

impl From<io::Error> for BackendError {
    fn from(e: io::Error) -> Self {
        BackendError::Io(e)
    }
}

impl From<serialport::Error> for BackendError {
    fn from(e: serialport::Error) -> Self {
        BackendError::Serial(e)
    }
}

pub trait Backend {
    fn execute(&mut self, op: &Op) -> Result<(), BackendError>;
}

/// Run every op in order, stopping at the first error. (Three lines with `?`.)
pub fn run_all(backend: &mut dyn Backend, ops: &[Op]) -> Result<(), BackendError> {
    todo!("Day 5")
}

// ------------------------------------------------------------------------------------------

/// Generic over the writer: `PrintBackend<Stdout>` in main, `PrintBackend<Vec<u8>>` in tests.
pub struct PrintBackend<W: Write> {
    out: W,
}

impl<W: Write> PrintBackend<W> {
    pub fn new(out: W) -> Self {
        PrintBackend { out }
    }

    pub fn into_inner(self) -> W {
        self.out
    }
}

impl<W: Write> Backend for PrintBackend<W> {
    /// Write `op.to_line()` followed by a newline (`writeln!(self.out, "{line}")?`).
    /// For `Op::Pause(reason)` write `# PAUSE: {reason}` instead.
    fn execute(&mut self, op: &Op) -> Result<(), BackendError> {
        todo!("Day 5")
    }
}

// ------------------------------------------------------------------------------------------

struct Polyline {
    /// Tool at or below Z0 (cutting / pen down) vs above (travelling).
    down: bool,
    points: Vec<[f64; 2]>,
}

/// A fake MCU. Tracks position, time and the fastest step rate, refuses to move with the
/// drivers disabled, and records the XY path for an SVG preview.
pub struct SimBackend {
    steps_per_mm: [f64; AXES],
    pos: [i64; AXES],
    time_us: u64,
    enabled: bool,
    spindle_pwm: u8,
    coolant: bool,
    max_step_rate: f64,
    segments: usize,
    last_xy: [f64; 2],
    paths: Vec<Polyline>,
}

impl SimBackend {
    pub fn new(cfg: &MachineConfig) -> Self {
        SimBackend {
            steps_per_mm: cfg.steps_per_mm,
            pos: [0; AXES],
            time_us: 0,
            enabled: false,
            spindle_pwm: 0,
            coolant: false,
            max_step_rate: 0.0,
            segments: 0,
            last_xy: [0.0, 0.0],
            paths: Vec::new(),
        }
    }

    pub fn position_steps(&self) -> [i64; AXES] {
        self.pos
    }

    pub fn position_mm(&self) -> Vec3 {
        std::array::from_fn(|a| self.pos[a] as f64 / self.steps_per_mm[a])
    }

    pub fn elapsed_s(&self) -> f64 {
        self.time_us as f64 / 1e6
    }

    pub fn max_step_rate(&self) -> f64 {
        self.max_step_rate
    }

    pub fn spindle_pwm(&self) -> u8 {
        self.spindle_pwm
    }

    pub fn coolant(&self) -> bool {
        self.coolant
    }

    pub fn summary(&self) -> String {
        let p = self.position_mm();
        format!(
            "simulation: {} segments, {:.2} s of machine time, ends at X{:.3} Y{:.3} Z{:.3}, \
             fastest axis {:.0} steps/s",
            self.segments,
            self.elapsed_s(),
            p[0],
            p[1],
            p[2],
            self.max_step_rate
        )
    }

    /// (Given.) Call this after every segment that moved.
    fn record_point(&mut self) {
        let p = self.position_mm();
        let xy = [p[0], p[1]];
        let down = p[2] <= 1e-9;
        match self.paths.last_mut() {
            Some(line) if line.down == down => line.points.push(xy),
            _ => self.paths.push(Polyline { down, points: vec![self.last_xy, xy] }),
        }
        self.last_xy = xy;
    }

    /// (Given.) Top view of the toolpath. Blue = tool down (Z <= 0), dashed red = travel.
    pub fn to_svg(&self) -> String {
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for line in &self.paths {
            for p in &line.points {
                for i in 0..2 {
                    min[i] = min[i].min(p[i]);
                    max[i] = max[i].max(p[i]);
                }
            }
        }
        if !min[0].is_finite() {
            (min, max) = ([0.0, 0.0], [1.0, 1.0]);
        }
        let size = (max[0] - min[0]).max(max[1] - min[1]).max(1.0);
        let margin = size * 0.05;
        let stroke = size / 300.0;
        let (vx, vy) = (min[0] - margin, -max[1] - margin); // SVG y points DOWN, so flip Y
        let (vw, vh) = (max[0] - min[0] + 2.0 * margin, max[1] - min[1] + 2.0 * margin);
        let mut svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{vx:.3} {vy:.3} {vw:.3} {vh:.3}\" \
             width=\"800\" height=\"{:.0}\" style=\"background:white\">\n",
            800.0 * vh / vw
        );
        for line in &self.paths {
            let pts: Vec<String> =
                line.points.iter().map(|p| format!("{:.3},{:.3}", p[0], -p[1])).collect();
            let style = if line.down {
                format!("stroke=\"royalblue\" stroke-width=\"{stroke}\"")
            } else {
                format!(
                    "stroke=\"tomato\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"",
                    stroke * 0.6,
                    stroke * 4.0,
                    stroke * 3.0
                )
            };
            svg.push_str(&format!(
                "<polyline fill=\"none\" stroke-linejoin=\"round\" {style} points=\"{}\"/>\n",
                pts.join(" ")
            ));
        }
        svg.push_str("</svg>\n");
        svg
    }
}

impl Backend for SimBackend {
    /// Behave like the MCU would:
    /// - `Enable(on)`: remember it. `Spindle`/`Coolant`: remember the values. `Flush`/`Pause`: nothing.
    /// - `Segment`: if it has steps but the drivers are disabled -> `BackendError::Safety`.
    ///   Steps but duration 0 -> also `Safety`. Otherwise add the steps to `pos`, add the
    ///   duration to `time_us`, count it, update `max_step_rate` (|steps| / seconds, per axis)
    ///   and, if it moved, call `self.record_point()`.
    fn execute(&mut self, op: &Op) -> Result<(), BackendError> {
        todo!("Day 5: a fake microcontroller")
    }
}

// ------------------------------------------------------------------------------------------

pub struct SerialBackend {
    port: Box<dyn serialport::SerialPort>,
    /// Bytes received but not yet split into lines.
    rx: Vec<u8>,
    /// How long to wait for an `ok`. A flush waits for the whole MCU queue to finish.
    pub reply_timeout: Duration,
}

impl SerialBackend {
    /// Open the port: `serialport::new(path, baud).timeout(Duration::from_millis(20)).open()?`
    /// Then wait (up to ~4 s) for the firmware to print `ready`. Classic Arduinos REBOOT when
    /// the port opens, so that banner tells you the firmware is up. Boards with native USB
    /// may not reboot: if you time out, print a note and carry on instead of failing.
    pub fn open(path: &str, baud: u32) -> Result<Self, BackendError> {
        todo!("Day 6")
    }

    /// Return the next complete line (without "\r\n") or `Timeout` once `deadline` passes.
    /// Keep a buffer (`self.rx`): if it already contains b'\n', split the line off
    /// (`self.rx.drain(..=pos)`) and return it. Otherwise `self.port.read(&mut buf)` and append.
    /// A read that fails with `io::ErrorKind::TimedOut` just means "nothing yet": keep looping.
    fn read_line(&mut self, deadline: Instant) -> Result<String, BackendError> {
        todo!("Day 6")
    }

    /// Write `line` + "\n", flush, then read lines until:
    ///   "ok"            -> Ok(())
    ///   "err ..."       -> Err(Mcu)
    ///   "ready"         -> Err(Mcu("restarted")): the MCU rebooted mid-job! (power/noise problem)
    ///   "aborted"       -> Err(Mcu)
    ///   anything else   -> print it and keep waiting
    fn send_line(&mut self, line: &str) -> Result<(), BackendError> {
        todo!("Day 6")
    }

    /// Software stop: write the single byte `!` (the firmware reacts immediately).
    /// Ignore errors here (`let _ = ...`): we're already handling a failure.
    pub fn abort(&mut self) {
        todo!("Day 6")
    }
}

impl Backend for SerialBackend {
    /// Lines go through `send_line`. `Pause(reason)`: print it and wait for Enter
    /// (`io::stdin().read_line(&mut String::new())`).
    fn execute(&mut self, op: &Op) -> Result<(), BackendError> {
        todo!("Day 6")
    }
}

// ======================= TESTS: this is the specification. Make them pass! =======================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::segments::Segment;

    #[test]
    fn print_backend_writes_lines() {
        let mut b = PrintBackend::new(Vec::new());
        run_all(&mut b, &[Op::Enable(true), Op::Pause("tool".into()), Op::Flush]).unwrap();
        assert_eq!(String::from_utf8(b.into_inner()).unwrap(), "E 1\n# PAUSE: tool\nF\n");
    }

    #[test]
    fn sim_refuses_motion_while_disabled() {
        let mut sim = SimBackend::new(&MachineConfig::default());
        let seg = Op::Segment(Segment { steps: [1, 0, 0], duration_us: 100 });
        assert!(matches!(sim.execute(&seg), Err(BackendError::Safety(_))));
        sim.execute(&Op::Enable(true)).unwrap();
        sim.execute(&seg).unwrap();
        assert_eq!(sim.position_steps(), [1, 0, 0]);
    }

    #[test]
    fn sim_tracks_time_and_rate() {
        let mut sim = SimBackend::new(&MachineConfig::default());
        run_all(
            &mut sim,
            &[Op::Enable(true), Op::Segment(Segment { steps: [40, 0, 0], duration_us: 10_000 })],
        )
        .unwrap();
        assert!((sim.elapsed_s() - 0.01).abs() < 1e-12);
        assert!((sim.max_step_rate() - 4000.0).abs() < 1e-9);
        assert!(sim.to_svg().contains("<polyline"));
    }
}
