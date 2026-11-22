//! Stage 2: words -> meaning.                                                      DAY 2
//!
//! G-code is *modal*: most codes switch a mode ON and it stays on until something changes it.
//! So the interpreter is a **state machine**: it holds the modes in [`ModalState`] and turns
//! each block into zero or more [`Command`]s, in plain **millimetres** and **absolute machine
//! coordinates**. After this stage nothing else needs to know about inches, G91 or G92.
//!
//! To support: G0 G1 G2 G3 G4 G17 G18 G19 G20 G21 G28 G90 G91 G92 G92.1
//!             (accept and ignore: G40 G43 G49 G54 G80 G91.1 G94)
//!             M0 M1 M2 M3 M4 M5 M6 M7 M8 M9 M30, words X Y Z I J K R F S P T H
//!
//! YOUR TASK: `Units::to_mm`, `Interpreter::execute`, `interpret_program`.
//! Run: `cargo test interpreter`. Read the tests — they ARE the specification.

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
    /// Warm-up: convert a length in these units to millimetres (1 inch = 25.4 mm).
    pub fn to_mm(self, v: f64) -> f64 {
        todo!("Day 2 warm-up: a two-arm match")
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
    /// `(first, second, perpendicular)` axis indices (0 = X, 1 = Y, 2 = Z). (Given.)
    /// The order makes "counter-clockwise" in (first, second) obey the right-hand rule
    /// around the perpendicular axis — that's why G18 is (Z, X) and not (X, Z).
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
    /// F exactly as written (current units per minute). Convert to mm/min when you USE it.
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
    /// `center` matters on the two axes of `plane` only. If the perpendicular axis changes,
    /// it moves linearly from start to `to` (a helix).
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
    /// Two codes from the same modal group on one line, e.g. `G0 G1`. The string names the
    /// group; the tests expect "motion" for G0/G1/G2/G3.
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

/// (Given.) G and M numbers may have one decimal (G92.1). Comparing floats with `==` is a
/// trap (0.1 + 0.2 != 0.3 in floating point!), so turn them into exact integers:
/// G1 -> Some(10), G92.1 -> Some(921), G1.23 -> None. Then you can `match` on them:
/// `match code10(value) { Some(10) => ..., Some(921) => ..., _ => unsupported }`
fn code10(value: f64) -> Option<i32> {
    let scaled = value * 10.0;
    let rounded = scaled.round();
    if (scaled - rounded).abs() < 1e-6 { Some(rounded as i32) } else { None }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Interpreter {
    pub state: ModalState,
    /// Where the machine is after the last command (machine coordinates, mm).
    pub position: Vec3,
    /// G92 offset:  machine = program + offset.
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

    /// Run one block and return the commands it produces.
    ///
    /// **Step A — sort the words.** Loop over `block.words`:
    /// - `G`/`M`: `match code10(value)` and put each code into a slot for its *modal group*
    ///   (motion, plane, units, distance, non-modal [G4 G28 G92 G92.1], spindle, coolant,
    ///   stop [M0 M1 M2 M30]). Slot already full -> `ModalGroupConflict(group_name)`.
    /// - `X Y Z I J K R F S P T H`: store in an `Option<f64>`; already `Some` -> `DuplicateWord`.
    /// - any other letter -> `UnsupportedWord`.
    ///   Tip: two private structs (`Codes`, `Words`) full of `Option`s, with
    ///   `#[derive(Default)]`, keep this tidy. Arrays work nicely: `axes: [Option<f64>; 3]`.
    ///
    /// **Step B — validate** before changing state: I/J/K/R only with G2/G3 + axis words;
    /// P only with G4; F, S, T, P not negative; G28/G92 and a motion code can't share axes.
    ///
    /// **Step C — execute in this order** (simplified RS274/NGC "order of execution"):
    ///  1 F   2 S   3 T   4 M6 -> `Pause`   5 M3/M4/M5 (also: new S while spinning)
    ///  6 M7/M8/M9   7 G4 -> `Dwell`   8 G17/18/19   9 G20/21   10 G90/91
    ///  11 G28 / G92 / G92.1   12 motion, if there are axis words   13 M0/M1 -> `Pause`, M2/M30 -> `ProgramEnd`
    ///
    /// **Targets:** for each axis WITH a word (convert the value to mm first):
    ///   absolute: `machine = value + self.offset[a]`;  incremental: `machine = self.position[a] + value`.
    ///   Axes without a word keep `self.position[a]`. Update `self.position` after motion!
    ///
    /// **Feed:** G1/G2/G3 need `self.state.feed` > 0 (convert with the CURRENT units),
    ///   otherwise `MissingFeedRate`. G0 needs no feed.
    ///
    /// **Arc centre:**
    ///   I/J/K format: `center[a] = start[a] + offset[a]` for the plane's two axes. Check the
    ///   radius from the centre to start and to end agree (else `InvalidArc`).
    ///   R format: see the guide, section "Finding the centre from R".
    ///
    /// **G92 X5** means "call the current position X5": `offset[a] = position[a] - 5mm`.
    /// **G28** (no switches, so home = machine 0): with axis words, rapid to that point first,
    ///   then rapid ONLY those axes to 0. Without axis words: rapid everything to 0.
    ///
    /// **Errors:** tests expect `InterpError { line_no: block.line_no, kind }`. Tip: write a
    /// private `fn execute_inner(...) -> Result<Vec<Command>, InterpErrorKind>` and attach the
    /// line number in ONE place with `.map_err(|kind| InterpError { line_no, kind })`.
    pub fn execute(&mut self, block: &Block) -> Result<Vec<Command>, InterpError> {
        todo!("Day 2: the heart of the interpreter")
    }
}

/// Interpret a whole program with ONE `Interpreter` (the state must carry over between
/// lines!). Collect all commands. Stop after a block that produced `ProgramEnd`.
pub fn interpret_program(blocks: &[Block]) -> Result<Vec<Command>, InterpError> {
    todo!("Day 2")
}

// ======================= TESTS: this is the specification. Make them pass! =======================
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
