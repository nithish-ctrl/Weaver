//! # cnc_host — "The competition" (reference solution)
//!
//! The whole controller is one pipeline. Every arrow is a pure function you can unit-test:
//!
//! ```text
//!  G-code text
//!     │  parser.rs        "G1 X10 F600"  ->  [G1, X10, F600]            (words, no meaning yet)
//!     ▼
//!  Blocks
//!     │  interpreter.rs   modal state machine: units, G90/G91, G92 ... ->  Linear{to:[10,0,0], feed:600}
//!     ▼
//!  Commands  (mm, absolute machine coordinates, nothing modal left)
//!     │  planner.rs       arcs -> lines (arc.rs), mm -> steps, speed limits, look-ahead
//!     ▼
//!  Actions   (straight moves with entry / cruise / exit speeds)
//!     │  segments.rs      trapezoid speed profile chopped into ~10 ms slices
//!     ▼
//!  Ops       (protocol.rs: "L 12 -3 0 10000" = 12 X steps, -3 Y steps, 0 Z steps in 10 000 µs)
//!     │  backend.rs       Serial (real MCU) | Sim (SVG + stats) | Print (stdout)
//!     ▼
//!  Microcontroller  (firmware/ — runs the Bresenham/DDA step loop, see dda.rs for a PC copy)
//! ```

// Clippy prefers iterators over `for a in 0..AXES { x[a] ... }`. With several arrays indexed by
// the same axis, the index loop reads more like the maths, so we keep it on purpose.
#![allow(clippy::needless_range_loop, clippy::collapsible_if)]

pub mod arc;
pub mod backend;
pub mod config;
pub mod dda;
pub mod interpreter;
pub mod parser;
pub mod planner;
pub mod protocol;
pub mod segments;

use std::fmt;

/// Number of axes (X, Y, Z). Using a constant instead of a magic `3` everywhere
/// makes adding an A axis later a one-line change (plus the firmware).
pub const AXES: usize = 3;

/// A point or vector in millimetres: `[x, y, z]`.
pub type Vec3 = [f64; AXES];

pub use config::MachineConfig;
pub use protocol::Op;

/// Anything that can go wrong while turning G-code text into Ops.
#[derive(Debug)]
pub enum CompileError {
    Parse(parser::ParseError),
    Interp(interpreter::InterpError),
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Parse(e) => write!(f, "{e}"),
            CompileError::Interp(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CompileError {}

// These two `From` impls are what make the `?` operator in `compile` work:
// `?` calls `From::from` to convert the stage's error into a CompileError.
impl From<parser::ParseError> for CompileError {
    fn from(e: parser::ParseError) -> Self {
        CompileError::Parse(e)
    }
}

impl From<interpreter::InterpError> for CompileError {
    fn from(e: interpreter::InterpError) -> Self {
        CompileError::Interp(e)
    }
}

/// The whole pipeline, minus the hardware: G-code text in, MCU operations out.
pub fn compile(gcode: &str, cfg: &MachineConfig) -> Result<Vec<Op>, CompileError> {
    let blocks = parser::parse_program(gcode)?;
    let commands = interpreter::interpret_program(&blocks)?;
    let actions = planner::plan(&commands, cfg);
    Ok(protocol::actions_to_ops(&actions, cfg))
}
