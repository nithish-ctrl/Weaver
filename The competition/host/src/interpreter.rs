//! Stage 2: words -> meaning.
//!
//! G-code is *modal*: most codes switch a mode ON and it stays on until something changes it.
//! `G1` on one line keeps the next lines doing feed moves; `G91` keeps coordinates relative;
//! `F600` keeps the feed rate. So the interpreter is a **state machine**: it holds the modes in
//! [`ModalState`] and turns each block into zero or more [`Command`]s.
//!
//! Commands are expressed in plain **millimetres** and **absolute machine coordinates**, so no
//! later stage ever has to think about inches, G91 or G92 again. That's the big idea here.
//!
//! Supported: G0 G1 G2 G3 G4 G17 G18 G19 G20 G21 G28 G90 G91 G92 G92.1
//!            (accepted, no effect: G40 G43 G49 G54 G80 G91.1 G94)
//!            M0 M1 M2 M3 M4 M5 M6 M7 M8 M9 M30, words X Y Z I J K R F S P T H

use crate::parser::{Block, Word};
use crate::{AXES, Vec3};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionMode {
    Rapid,  // G0
    Linear, // G1
    ArcCw,  // G2
    ArcCcw, // G3
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Mm,   // G21
    Inch, // G20
}

impl Units {
    pub fn to_mm(self, v: f64) -> f64 {
        match self {
            Units::Mm => v,
            Units::Inch => v * 25.4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceMode {
    Absolute,    // G90
    Incremental, // G91
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plane {
    XY, // G17
    ZX, // G18
    YZ, // G19
}

impl Plane {
    /// `(first, second, perpendicular)` axis indices. The order is chosen so that
    /// "counter-clockwise" in (first, second) obeys the right-hand rule around the
    /// perpendicular axis — that's why G18 is (Z, X) and not (X, Z).
    pub fn axes(self) -> (usize, usize, usize) {
        match self {
            Plane::XY => (0, 1, 2),
            Plane::ZX => (2, 0, 1),
            Plane::YZ => (1, 2, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpindleState {
    Off, // M5
    Cw,  // M3
    Ccw, // M4
}

/// Every mode that survives from one line to the next.
#[derive(Debug, Clone, PartialEq)]
pub struct ModalState {
    pub motion: MotionMode,
    pub units: Units,
    pub distance: DistanceMode,
    pub plane: Plane,
    /// F exactly as written (current units per minute). Converted to mm/min when used,
    /// because the RS274 standard says F is in whatever units are active at move time.
    pub feed: Option<f64>,
    pub spindle: SpindleState,
    pub spindle_rpm: f64,
    pub coolant: bool,
    pub tool: u32,
}

impl Default for ModalState {
    fn default() -> Self {
        ModalState {
            motion: MotionMode::Rapid,
            units: Units::Mm,
            distance: DistanceMode::Absolute,
            plane: Plane::XY,
            feed: None,
            spindle: SpindleState::Off,
            spindle_rpm: 0.0,
            coolant: false,
            tool: 0,
        }
    }
}

/// What the rest of the system should do. Millimetres, absolute machine coordinates.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Rapid { to: Vec3 },
    Linear { to: Vec3, feed_mm_min: f64 },
    /// `center` only matters on the two axes of `plane`. The perpendicular axis moves
    /// linearly from start to `to` (a helix) if it changes.
    Arc { to: Vec3, center: Vec3, clockwise: bool, plane: Plane, feed_mm_min: f64 },
    Dwell { seconds: f64 },
    Spindle { state: SpindleState, rpm: f64 },
    Coolant { on: bool },
    /// Stop and wait for the operator (M0, M1, tool change M6).
    Pause { reason: String },
    ProgramEnd,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InterpErrorKind {
    UnsupportedG(f64),
    UnsupportedM(f64),
    UnsupportedWord(char),
    DuplicateWord(char),
    /// Two codes from the same modal group on one line, e.g. `G0 G1`.
    ModalGroupConflict(&'static str),
    /// e.g. `G92 G1 X5`: both want the X word.
    AxisWordsUsedTwice,
    MissingFeedRate,
    Missing(&'static str),
    BadValue(String),
    InvalidArc(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpError {
    pub line_no: usize,
    pub kind: InterpErrorKind,
}

impl fmt::Display for InterpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use InterpErrorKind::*;
        write!(f, "line {}: ", self.line_no)?;
        match &self.kind {
            UnsupportedG(v) => write!(f, "G{v} is not supported"),
            UnsupportedM(v) => write!(f, "M{v} is not supported"),
            UnsupportedWord(c) => write!(f, "word `{c}` is not supported"),
            DuplicateWord(c) => write!(f, "word `{c}` appears twice"),
            ModalGroupConflict(g) => write!(f, "two {g} codes on the same line"),
            AxisWordsUsedTwice => write!(f, "axis words used by both G28/G92 and a motion code"),
            MissingFeedRate => write!(f, "feed move with no feed rate (add an F word)"),
            Missing(what) => write!(f, "{what}"),
            BadValue(why) => write!(f, "{why}"),
            InvalidArc(why) => write!(f, "invalid arc: {why}"),
        }
    }
}

impl std::error::Error for InterpError {}

// ---------------------------------------------------------------------------------------------
// Step A of each block: sort the words into "which codes" and "which values".
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NonModal {
    Dwell,       // G4
    Home,        // G28
    SetOffset,   // G92
    ClearOffset, // G92.1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Pause, // M0 M1
    End,   // M2 M30
}

/// The codes found on one line, one slot per modal group.
#[derive(Debug, Default)]
struct Codes {
    motion: Option<MotionMode>,
    non_modal: Option<NonModal>,
    plane: Option<Plane>,
    units: Option<Units>,
    distance: Option<DistanceMode>,
    spindle: Option<SpindleState>,
    coolant: Option<bool>,
    stop: Option<Stop>,
    tool_change: bool,
}

/// The value words found on one line.
#[derive(Debug, Default)]
struct Words {
    axes: [Option<f64>; AXES],    // X Y Z
    offsets: [Option<f64>; AXES], // I J K (arc centre offsets, always relative to the start)
    r: Option<f64>,
    f: Option<f64>,
    s: Option<f64>,
    p: Option<f64>,
    t: Option<f64>,
    h: Option<f64>,
}

/// G and M numbers may have one decimal (G92.1). Comparing floats with `==` is a trap
/// (0.1 + 0.2 != 0.3), so turn them into exact integers: G1 -> 10, G92.1 -> 921.
fn code10(value: f64) -> Option<i32> {
    let scaled = value * 10.0;
    let rounded = scaled.round();
    if (scaled - rounded).abs() < 1e-6 { Some(rounded as i32) } else { None }
}

/// Put `value` in an empty slot, or report which modal group got two codes.
fn put<T>(slot: &mut Option<T>, value: T, group: &'static str) -> Result<(), InterpErrorKind> {
    if slot.is_some() {
        return Err(InterpErrorKind::ModalGroupConflict(group));
    }
    *slot = Some(value);
    Ok(())
}

fn set_once(slot: &mut Option<f64>, letter: char, value: f64) -> Result<(), InterpErrorKind> {
    if slot.is_some() {
        return Err(InterpErrorKind::DuplicateWord(letter));
    }
    *slot = Some(value);
    Ok(())
}

fn classify(block: &Block) -> Result<(Codes, Words), InterpErrorKind> {
    use InterpErrorKind::*;
    let mut c = Codes::default();
    let mut w = Words::default();

    for &Word { letter, value } in &block.words {
        match letter {
            'G' => match code10(value) {
                Some(0) => put(&mut c.motion, MotionMode::Rapid, "motion")?,
                Some(10) => put(&mut c.motion, MotionMode::Linear, "motion")?,
                Some(20) => put(&mut c.motion, MotionMode::ArcCw, "motion")?,
                Some(30) => put(&mut c.motion, MotionMode::ArcCcw, "motion")?,
                Some(40) => put(&mut c.non_modal, NonModal::Dwell, "non-modal")?,
                Some(170) => put(&mut c.plane, Plane::XY, "plane")?,
                Some(180) => put(&mut c.plane, Plane::ZX, "plane")?,
                Some(190) => put(&mut c.plane, Plane::YZ, "plane")?,
                Some(200) => put(&mut c.units, Units::Inch, "units")?,
                Some(210) => put(&mut c.units, Units::Mm, "units")?,
                Some(280) => put(&mut c.non_modal, NonModal::Home, "non-modal")?,
                Some(900) => put(&mut c.distance, DistanceMode::Absolute, "distance")?,
                Some(910) => put(&mut c.distance, DistanceMode::Incremental, "distance")?,
                Some(920) => put(&mut c.non_modal, NonModal::SetOffset, "non-modal")?,
                Some(921) => put(&mut c.non_modal, NonModal::ClearOffset, "non-modal")?,
                // CAM software loves "safety lines" full of cancel codes. They're harmless here:
                // G40 cutter comp off, G43 tool length comp (we treat every tool length as 0),
                // G49 tool length off, G54 first work offset, G80 cancel canned cycle,
                // G91.1 incremental IJK (our only arc mode), G94 feed per minute (our only mode).
                Some(400 | 430 | 490 | 540 | 800 | 911 | 940) => {}
                _ => return Err(UnsupportedG(value)),
            },
            'M' => match code10(value) {
                Some(0 | 10) => put(&mut c.stop, Stop::Pause, "stop")?,
                Some(20 | 300) => put(&mut c.stop, Stop::End, "stop")?,
                Some(30) => put(&mut c.spindle, SpindleState::Cw, "spindle")?,
                Some(40) => put(&mut c.spindle, SpindleState::Ccw, "spindle")?,
                Some(50) => put(&mut c.spindle, SpindleState::Off, "spindle")?,
                Some(60) => c.tool_change = true,
                Some(70 | 80) => put(&mut c.coolant, true, "coolant")?,
                Some(90) => put(&mut c.coolant, false, "coolant")?,
                _ => return Err(UnsupportedM(value)),
            },
            'X' => set_once(&mut w.axes[0], letter, value)?,
            'Y' => set_once(&mut w.axes[1], letter, value)?,
            'Z' => set_once(&mut w.axes[2], letter, value)?,
            'I' => set_once(&mut w.offsets[0], letter, value)?,
            'J' => set_once(&mut w.offsets[1], letter, value)?,
            'K' => set_once(&mut w.offsets[2], letter, value)?,
            'R' => set_once(&mut w.r, letter, value)?,
            'F' => set_once(&mut w.f, letter, value)?,
            'S' => set_once(&mut w.s, letter, value)?,
            'P' => set_once(&mut w.p, letter, value)?,
            'T' => set_once(&mut w.t, letter, value)?,
            'H' => set_once(&mut w.h, letter, value)?,
            other => return Err(UnsupportedWord(other)),
        }
    }
    Ok((c, w))
}

// ---------------------------------------------------------------------------------------------
// Step B: execute, in the order the RS274/NGC standard prescribes (simplified).
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Interpreter {
    pub state: ModalState,
    /// Where the machine is (after the last command), machine coordinates, mm.
    pub position: Vec3,
    /// G92 offset. machine = program + offset.
    pub offset: Vec3,
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}

impl Interpreter {
    pub fn new() -> Self {
        Interpreter { state: ModalState::default(), position: [0.0; AXES], offset: [0.0; AXES] }
    }

    /// Run one block. On error, the error carries the block's line number.
    pub fn execute(&mut self, block: &Block) -> Result<Vec<Command>, InterpError> {
        self.execute_inner(block).map_err(|kind| InterpError { line_no: block.line_no, kind })
    }

    fn execute_inner(&mut self, block: &Block) -> Result<Vec<Command>, InterpErrorKind> {
        use InterpErrorKind::*;
        let (codes, w) = classify(block)?;
        let mut out = Vec::new();

        // --- validate before changing any state --------------------------------------------
        let has_axes = w.axes.iter().any(Option::is_some);
        let axes_for_non_modal =
            matches!(codes.non_modal, Some(NonModal::Home | NonModal::SetOffset)) && has_axes;
        if axes_for_non_modal && codes.motion.is_some() {
            return Err(AxisWordsUsedTwice);
        }
        let motion_after = codes.motion.unwrap_or(self.state.motion);
        let is_arc = matches!(motion_after, MotionMode::ArcCw | MotionMode::ArcCcw);
        let has_arc_words = w.offsets.iter().any(Option::is_some) || w.r.is_some();
        if has_arc_words && !(is_arc && has_axes && !axes_for_non_modal) {
            return Err(BadValue("I, J, K and R are only used by G2/G3 moves with an end point".into()));
        }
        if w.p.is_some() && codes.non_modal != Some(NonModal::Dwell) {
            return Err(BadValue("P is only used with G4 (dwell)".into()));
        }
        for (letter, v) in [('F', w.f), ('S', w.s), ('T', w.t), ('P', w.p)] {
            if let Some(v) = v {
                if v < 0.0 {
                    return Err(BadValue(format!("{letter}{v} must not be negative")));
                }
            }
        }

        // 1. feed rate, 2. spindle speed, 3. tool select
        if let Some(f) = w.f {
            self.state.feed = Some(f);
        }
        if let Some(s) = w.s {
            self.state.spindle_rpm = s;
        }
        if let Some(t) = w.t {
            self.state.tool = t as u32;
        }

        // 4. tool change: we have no tool changer, so ask the operator.
        if codes.tool_change {
            out.push(Command::Pause { reason: format!("tool change: insert tool T{}", self.state.tool) });
        }

        // 5. spindle on/off (or a new S while it's running)
        if let Some(sp) = codes.spindle {
            self.state.spindle = sp;
            out.push(Command::Spindle { state: sp, rpm: self.state.spindle_rpm });
        } else if w.s.is_some() && self.state.spindle != SpindleState::Off {
            out.push(Command::Spindle { state: self.state.spindle, rpm: self.state.spindle_rpm });
        }

        // 6. coolant
        if let Some(on) = codes.coolant {
            self.state.coolant = on;
            out.push(Command::Coolant { on });
        }

        // 7. dwell (P is seconds, like LinuxCNC/GRBL — Marlin uses milliseconds!)
        if codes.non_modal == Some(NonModal::Dwell) {
            let seconds = w.p.ok_or(Missing("G4 needs P<seconds>"))?;
            out.push(Command::Dwell { seconds });
        }

        // 8-10. plane, units, distance mode
        if let Some(p) = codes.plane {
            self.state.plane = p;
        }
        if let Some(u) = codes.units {
            self.state.units = u;
        }
        if let Some(d) = codes.distance {
            self.state.distance = d;
        }

        // 11. G28 / G92 / G92.1
        match codes.non_modal {
            Some(NonModal::Home) => {
                // We have no homing switches, so "home" = machine position 0 (where the machine
                // was when it powered on). LinuxCNC-style: with axis words, first rapid to that
                // intermediate point, then only those axes go home. `G28 G91 Z0` = "lift Z home".
                if has_axes {
                    let via = self.target(&w.axes);
                    out.push(Command::Rapid { to: via });
                    let mut home = via;
                    for a in 0..AXES {
                        if w.axes[a].is_some() {
                            home[a] = 0.0;
                        }
                    }
                    out.push(Command::Rapid { to: home });
                    self.position = home;
                } else {
                    out.push(Command::Rapid { to: [0.0; AXES] });
                    self.position = [0.0; AXES];
                }
            }
            Some(NonModal::SetOffset) => {
                if !has_axes {
                    return Err(Missing("G92 needs at least one axis word"));
                }
                // "Pretend the current position is X..." -> offset = machine - wanted
                for a in 0..AXES {
                    if let Some(v) = w.axes[a] {
                        self.offset[a] = self.position[a] - self.state.units.to_mm(v);
                    }
                }
            }
            Some(NonModal::ClearOffset) => self.offset = [0.0; AXES],
            Some(NonModal::Dwell) | None => {}
        }

        // 12. motion
        if let Some(m) = codes.motion {
            self.state.motion = m;
        }
        if has_axes && !axes_for_non_modal {
            let cmd = self.motion(&w)?;
            out.push(cmd);
        }

        // 13. stop / end
        match codes.stop {
            Some(Stop::Pause) => out.push(Command::Pause { reason: "program pause (M0/M1)".into() }),
            Some(Stop::End) => {
                self.state.spindle = SpindleState::Off;
                self.state.coolant = false;
                out.push(Command::ProgramEnd);
            }
            None => {}
        }

        Ok(out)
    }

    /// Where the axis words take us, in machine coordinates (mm).
    fn target(&self, axes: &[Option<f64>; AXES]) -> Vec3 {
        let mut to = self.position;
        for a in 0..AXES {
            if let Some(v) = axes[a] {
                let v = self.state.units.to_mm(v);
                to[a] = match self.state.distance {
                    DistanceMode::Absolute => v + self.offset[a],
                    DistanceMode::Incremental => self.position[a] + v,
                };
            }
        }
        to
    }

    fn feed_mm_min(&self) -> Result<f64, InterpErrorKind> {
        match self.state.feed {
            Some(f) if f > 0.0 => Ok(self.state.units.to_mm(f)),
            _ => Err(InterpErrorKind::MissingFeedRate),
        }
    }

    fn motion(&mut self, w: &Words) -> Result<Command, InterpErrorKind> {
        let to = self.target(&w.axes);
        let cmd = match self.state.motion {
            MotionMode::Rapid => Command::Rapid { to },
            MotionMode::Linear => Command::Linear { to, feed_mm_min: self.feed_mm_min()? },
            MotionMode::ArcCw | MotionMode::ArcCcw => {
                let clockwise = self.state.motion == MotionMode::ArcCw;
                let feed_mm_min = self.feed_mm_min()?;
                let center = self.arc_center(w, to, clockwise)?;
                Command::Arc { to, center, clockwise, plane: self.state.plane, feed_mm_min }
            }
        };
        self.position = to;
        Ok(cmd)
    }

    fn arc_center(&self, w: &Words, to: Vec3, clockwise: bool) -> Result<Vec3, InterpErrorKind> {
        use InterpErrorKind::*;
        let (a0, a1, _) = self.state.plane.axes();
        let from = self.position;
        let mut center = from;

        if let Some(r) = w.r {
            // Radius format: find the centre from start, end and radius.
            let r = self.state.units.to_mm(r);
            let (dx, dy) = (to[a0] - from[a0], to[a1] - from[a1]);
            let chord = dx.hypot(dy);
            if chord < 1e-9 {
                return Err(InvalidArc("R format cannot make a full circle; use I/J/K".into()));
            }
            if r.abs() * 2.0 < chord - 0.01 {
                return Err(InvalidArc(format!("R{r} is too small to reach the end point")));
            }
            // Distance from the chord's midpoint to the centre (Pythagoras).
            let h = (r * r - (chord / 2.0).powi(2)).max(0.0).sqrt();
            // Unit vector pointing to the LEFT of the chord direction (rotate 90° CCW).
            let (left0, left1) = (-dy / chord, dx / chord);
            // Going CCW around a centre, the centre is on your left; CW -> on your right.
            // Negative R means "the long way round" (> 180°): centre on the other side.
            let mut side = if clockwise { -1.0 } else { 1.0 };
            if r < 0.0 {
                side = -side;
            }
            center[a0] = from[a0] + dx / 2.0 + side * h * left0;
            center[a1] = from[a1] + dy / 2.0 + side * h * left1;
        } else {
            // Centre format: I/J/K are offsets from the START point to the centre.
            if w.offsets[a0].is_none() && w.offsets[a1].is_none() {
                return Err(Missing("G2/G3 needs I/J/K offsets for the active plane, or R"));
            }
            center[a0] = from[a0] + self.state.units.to_mm(w.offsets[a0].unwrap_or(0.0));
            center[a1] = from[a1] + self.state.units.to_mm(w.offsets[a1].unwrap_or(0.0));
            let r_start = (from[a0] - center[a0]).hypot(from[a1] - center[a1]);
            let r_end = (to[a0] - center[a0]).hypot(to[a1] - center[a1]);
            if r_start < 1e-9 {
                return Err(InvalidArc("radius is zero".into()));
            }
            if (r_start - r_end).abs() > 0.005 + 0.001 * r_start {
                return Err(InvalidArc(format!(
                    "radius at start ({r_start:.4} mm) differs from radius at end ({r_end:.4} mm)"
                )));
            }
        }
        Ok(center)
    }
}

/// Interpret a whole program. Everything after M2/M30 is ignored, like a real controller.
pub fn interpret_program(blocks: &[Block]) -> Result<Vec<Command>, InterpError> {
    let mut interp = Interpreter::new();
    let mut out = Vec::new();
    for block in blocks {
        let cmds = interp.execute(block)?;
        let ended = cmds.contains(&Command::ProgramEnd);
        out.extend(cmds);
        if ended {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_program;

    fn run(src: &str) -> Result<Vec<Command>, InterpError> {
        interpret_program(&parse_program(src).unwrap())
    }

    fn run_ok(src: &str) -> Vec<Command> {
        run(src).unwrap()
    }

    fn err_kind(src: &str) -> InterpErrorKind {
        run(src).unwrap_err().kind
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn linear_move_mm() {
        assert_eq!(
            run_ok("G21 G90 G1 X10 Y5 F600"),
            vec![Command::Linear { to: [10.0, 5.0, 0.0], feed_mm_min: 600.0 }]
        );
    }

    #[test]
    fn rapid_needs_no_feed() {
        assert_eq!(run_ok("G0 Z5"), vec![Command::Rapid { to: [0.0, 0.0, 5.0] }]);
    }

    #[test]
    fn inches_are_converted() {
        assert_eq!(
            run_ok("G20 G1 X1 F10"),
            vec![Command::Linear { to: [25.4, 0.0, 0.0], feed_mm_min: 254.0 }]
        );
    }

    #[test]
    fn incremental_mode_accumulates() {
        let cmds = run_ok("G91 G1 X1 F100\nX1\nY-2");
        assert_eq!(cmds[1], Command::Linear { to: [2.0, 0.0, 0.0], feed_mm_min: 100.0 });
        assert_eq!(cmds[2], Command::Linear { to: [2.0, -2.0, 0.0], feed_mm_min: 100.0 });
    }

    #[test]
    fn motion_mode_and_feed_are_modal() {
        let cmds = run_ok("G1 X1 F100\nX2\nG0 X3\nX4");
        assert!(matches!(cmds[1], Command::Linear { feed_mm_min, .. } if feed_mm_min == 100.0));
        assert!(matches!(cmds[3], Command::Rapid { .. }));
    }

    #[test]
    fn feed_move_without_f_is_an_error() {
        assert_eq!(err_kind("G1 X1"), InterpErrorKind::MissingFeedRate);
    }

    #[test]
    fn two_motion_codes_conflict() {
        assert_eq!(err_kind("G0 G1 X1"), InterpErrorKind::ModalGroupConflict("motion"));
    }

    #[test]
    fn duplicate_word() {
        assert_eq!(err_kind("G0 X1 X2"), InterpErrorKind::DuplicateWord('X'));
    }

    #[test]
    fn unsupported_codes() {
        assert_eq!(err_kind("G5 X1"), InterpErrorKind::UnsupportedG(5.0));
        assert_eq!(err_kind("M99"), InterpErrorKind::UnsupportedM(99.0));
        assert_eq!(err_kind("G0 A5"), InterpErrorKind::UnsupportedWord('A'));
    }

    #[test]
    fn errors_carry_the_line_number() {
        assert_eq!(run("G21\n\nG1 X1").unwrap_err().line_no, 3);
    }

    #[test]
    fn g92_shifts_program_coordinates() {
        let cmds = run_ok("G0 X10\nG92 X0\nG1 X5 F100\nG92.1\nG0 X0");
        assert_eq!(cmds[1], Command::Linear { to: [15.0, 0.0, 0.0], feed_mm_min: 100.0 });
        assert_eq!(cmds[2], Command::Rapid { to: [0.0, 0.0, 0.0] });
    }

    #[test]
    fn g28_with_incremental_z0_only_lifts_z_home() {
        let cmds = run_ok("G0 X5 Y5 Z5\nG28 G91 Z0");
        assert_eq!(cmds[1], Command::Rapid { to: [5.0, 5.0, 5.0] });
        assert_eq!(cmds[2], Command::Rapid { to: [5.0, 5.0, 0.0] });
    }

    #[test]
    fn spindle_and_coolant() {
        let cmds = run_ok("S1000 M3\nM8\nS2000\nM5 M9");
        assert_eq!(cmds[0], Command::Spindle { state: SpindleState::Cw, rpm: 1000.0 });
        assert_eq!(cmds[1], Command::Coolant { on: true });
        assert_eq!(cmds[2], Command::Spindle { state: SpindleState::Cw, rpm: 2000.0 });
        assert_eq!(cmds[3], Command::Spindle { state: SpindleState::Off, rpm: 2000.0 });
        assert_eq!(cmds[4], Command::Coolant { on: false });
    }

    #[test]
    fn dwell_needs_p() {
        assert_eq!(run_ok("G4 P1.5"), vec![Command::Dwell { seconds: 1.5 }]);
        assert!(matches!(err_kind("G4"), InterpErrorKind::Missing(_)));
    }

    #[test]
    fn tool_change_pauses() {
        assert!(matches!(run_ok("T2 M6")[0], Command::Pause { .. }));
    }

    #[test]
    fn program_end_stops_interpretation() {
        let cmds = run_ok("G0 X1\nM30\nG0 X99");
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[1], Command::ProgramEnd);
    }

    #[test]
    fn cam_safety_line_is_accepted() {
        assert_eq!(run_ok("G90 G94 G91.1 G40 G49 G17\nG21\nG54"), vec![]);
    }

    #[test]
    fn arc_ijk_center() {
        let cmds = run_ok("G17 G2 X10 Y0 I5 J0 F100");
        match &cmds[0] {
            Command::Arc { to, center, clockwise, plane, .. } => {
                assert!(close(*to, [10.0, 0.0, 0.0]));
                assert!(close(*center, [5.0, 0.0, 0.0]));
                assert!(*clockwise);
                assert_eq!(*plane, Plane::XY);
            }
            other => panic!("expected an arc, got {other:?}"),
        }
    }

    #[test]
    fn arc_r_format_picks_the_short_way_for_positive_r() {
        // From (0,0) to (10,0), CW, R10: centre is BELOW the chord (to the right of +X).
        let cmds = run_ok("G2 X10 Y0 R10 F100");
        let Command::Arc { center, .. } = cmds[0] else { panic!("not an arc") };
        assert!((center[0] - 5.0).abs() < 1e-9);
        assert!((center[1] + 75f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn arc_r_format_negative_r_goes_the_long_way() {
        let cmds = run_ok("G2 X10 Y0 R-10 F100");
        let Command::Arc { center, .. } = cmds[0] else { panic!("not an arc") };
        assert!((center[1] - 75f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn arc_with_inconsistent_radius_is_rejected() {
        assert!(matches!(err_kind("G2 X10 Y0 I1 J0 F100"), InterpErrorKind::InvalidArc(_)));
    }

    #[test]
    fn arc_words_without_arc_are_rejected() {
        assert!(matches!(err_kind("G1 X1 I5 F100"), InterpErrorKind::BadValue(_)));
    }
}
