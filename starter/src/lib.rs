//! # Your CNC controller (starter)
//!
//! ```text
//!  G-code text
//!     │  parser.rs        DAY 1   "G1 X10 F600"  ->  [G1, X10, F600]
//!     ▼
//!  Blocks
//!     │  interpreter.rs   DAY 2   modal state machine ->  Linear{to:[10,0,0], feed:600}
//!     ▼
//!  Commands  (mm, absolute machine coordinates)
//!     │  arc.rs           DAY 3   G2/G3 -> short lines
//!     │  planner.rs       DAY 4   mm -> steps, speed limits, look-ahead
//!     ▼
//!  Actions   (straight moves with entry / cruise / exit speeds)
//!     │  segments.rs      DAY 4   trapezoid -> ~10 ms slices
//!     ▼
//!  Ops       (protocol.rs DAY 5: "L 12 -3 0 10000")
//!     │  backend.rs       DAY 5-6 Sim | Print | Serial
//!     ▼
//!  Microcontroller (firmware/cnc_mcu, DAY 5; dda.rs is its PC twin)
//! ```
//!
//! Work stage by stage: `cargo test parser`, then `cargo test interpreter`, ...
//! A test that panics with "not yet implemented" just means: your turn.

// REMOVE THIS LINE when you've implemented everything: it hides the "unused" warnings that
// all the `todo!()` stubs would otherwise cause. Those warnings are useful once you're done!
#![allow(unused_variables, dead_code, unused_mut, unused_imports)]
// Index loops (`for a in 0..AXES`) read like the maths here; tell clippy that's on purpose.
#![allow(clippy::needless_range_loop, clippy::collapsible_if)]
// The hint comments use free-form indented lists; don't nag about their Markdown formatting.
#![allow(clippy::doc_lazy_continuation, clippy::doc_overindented_list_items)]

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

/// Number of axes (X, Y, Z).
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

// These `From` impls are what make `?` work in `compile` below: `?` calls `From::from`
// to turn a ParseError / InterpError into a CompileError automatically.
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

/// The whole pipeline, minus the hardware. (Given — it's just the stages glued together.)
pub fn compile(gcode: &str, cfg: &MachineConfig) -> Result<Vec<Op>, CompileError> {
    let blocks = parser::parse_program(gcode)?;
    let commands = interpreter::interpret_program(&blocks)?;
    let actions = planner::plan(&commands, cfg);
    Ok(protocol::actions_to_ops(&actions, cfg))
}
