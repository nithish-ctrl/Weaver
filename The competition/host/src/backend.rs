//! Stage 6: where the ops go.
//!
//! The `Backend` trait is the most important design decision in this project: everything
//! above it is plain, testable Rust that never touches hardware. Below it you can plug in
//! * `SimBackend`    — pretends to be the MCU, draws an SVG, checks safety. No hardware needed.
//! * `PrintBackend`  — writes the protocol lines to any `Write` (stdout, a file, a Vec in tests).
//! * `SerialBackend` — the real thing: USB-serial to the microcontroller.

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

/// Run every op, stopping at the first error. `&mut dyn Backend` = "any backend, chosen at runtime".
pub fn run_all(backend: &mut dyn Backend, ops: &[Op]) -> Result<(), BackendError> {
    for op in ops {
        backend.execute(op)?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------
// PrintBackend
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
    fn execute(&mut self, op: &Op) -> Result<(), BackendError> {
        match (op.to_line(), op) {
            (Some(line), _) => writeln!(self.out, "{line}")?,
            (None, Op::Pause(reason)) => writeln!(self.out, "# PAUSE: {reason}")?,
            (None, _) => {}
        }
        Ok(())
    }
}

// ------------------------------------------------------------------------------------------
// SimBackend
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

    /// Highest steps-per-second any axis was asked for. Compare with what your MCU can do!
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

    /// Top view of the toolpath. Blue = tool down (Z <= 0), dashed red = travel above Z0.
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
        // origin cross
        svg.push_str(&format!(
            "<path d=\"M {} 0 H {} M 0 {} V {}\" stroke=\"gray\" stroke-width=\"{}\"/>\n",
            -margin,
            margin,
            -margin,
            margin,
            stroke / 2.0
        ));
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
    fn execute(&mut self, op: &Op) -> Result<(), BackendError> {
        match op {
            Op::Enable(on) => self.enabled = *on,
            Op::Segment(seg) => {
                let moves = seg.steps != [0; AXES];
                if moves && !self.enabled {
                    return Err(BackendError::Safety("motion requested while drivers are disabled".into()));
                }
                if moves && seg.duration_us == 0 {
                    return Err(BackendError::Safety("segment with steps but zero duration".into()));
                }
                let seconds = seg.duration_us as f64 / 1e6;
                for a in 0..AXES {
                    self.pos[a] += seg.steps[a] as i64;
                    if seconds > 0.0 {
                        self.max_step_rate = self.max_step_rate.max(seg.steps[a].unsigned_abs() as f64 / seconds);
                    }
                }
                self.time_us += seg.duration_us as u64;
                self.segments += 1;
                if moves {
                    self.record_point();
                }
            }
            Op::Spindle { pwm, .. } => self.spindle_pwm = *pwm,
            Op::Coolant(on) => self.coolant = *on,
            Op::Flush | Op::Pause(_) => {}
        }
        Ok(())
    }
}

// ------------------------------------------------------------------------------------------
// SerialBackend
// ------------------------------------------------------------------------------------------

pub struct SerialBackend {
    port: Box<dyn serialport::SerialPort>,
    /// Bytes received but not yet split into lines.
    rx: Vec<u8>,
    /// How long we wait for an `ok`. A flush waits for the whole MCU queue to finish.
    pub reply_timeout: Duration,
}

impl SerialBackend {
    /// Open the port and wait for the firmware's `ready` banner.
    pub fn open(path: &str, baud: u32) -> Result<Self, BackendError> {
        let port = serialport::new(path, baud).timeout(Duration::from_millis(20)).open()?;
        let mut me = SerialBackend { port, rx: Vec::new(), reply_timeout: Duration::from_secs(30) };

        // Classic Arduinos (Uno/Nano) REBOOT when the port is opened (DTR line). The bootloader
        // takes ~1-2 s, then our firmware prints "ready". Boards with native USB (ESP32-S3,
        // Pico...) don't reboot, so we may never see it — that's fine, just continue.
        let deadline = Instant::now() + Duration::from_secs(4);
        loop {
            match me.read_line(deadline) {
                Ok(line) if line == "ready" => break,
                Ok(_) => continue,
                Err(BackendError::Timeout(_)) => {
                    eprintln!("note: no 'ready' banner from the MCU (board may not auto-reset); continuing");
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(me)
    }

    /// Next complete line from the MCU, or Timeout at `deadline`.
    fn read_line(&mut self, deadline: Instant) -> Result<String, BackendError> {
        loop {
            if let Some(pos) = self.rx.iter().position(|&b| b == b'\n') {
                let raw: Vec<u8> = self.rx.drain(..=pos).collect();
                return Ok(String::from_utf8_lossy(&raw).trim().to_string());
            }
            if Instant::now() >= deadline {
                return Err(BackendError::Timeout("no reply from the microcontroller".into()));
            }
            let mut buf = [0u8; 256];
            match self.port.read(&mut buf) {
                Ok(n) => self.rx.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::TimedOut => {} // nothing yet, keep waiting
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Send one line and wait for `ok`.
    fn send_line(&mut self, line: &str) -> Result<(), BackendError> {
        self.port.write_all(line.as_bytes())?;
        self.port.write_all(b"\n")?;
        self.port.flush()?;

        let deadline = Instant::now() + self.reply_timeout;
        loop {
            let reply = self.read_line(deadline)?;
            match reply.as_str() {
                "ok" => return Ok(()),
                "" => continue,
                "ready" => {
                    return Err(BackendError::Mcu(
                        "MCU restarted mid-job (power glitch? motor noise on USB?)".into(),
                    ))
                }
                "aborted" => return Err(BackendError::Mcu("MCU aborted".into())),
                r if r.starts_with("err") => {
                    return Err(BackendError::Mcu(format!("rejected `{line}`: {r}")))
                }
                other => eprintln!("mcu says: {other}"), // e.g. a status line; keep waiting
            }
        }
    }

    /// Emergency stop in software: the MCU handles `!` immediately, without a newline.
    /// (Software is NOT a real E-stop. Wire a physical one that cuts motor power.)
    pub fn abort(&mut self) {
        let _ = self.port.write_all(b"!");
        let _ = self.port.flush();
    }
}

impl Backend for SerialBackend {
    fn execute(&mut self, op: &Op) -> Result<(), BackendError> {
        if let Some(line) = op.to_line() {
            return self.send_line(&line);
        }
        if let Op::Pause(reason) = op {
            println!("\nPAUSED: {reason}. Press Enter to continue...");
            let mut answer = String::new();
            io::stdin().read_line(&mut answer)?;
        }
        Ok(())
    }
}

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
