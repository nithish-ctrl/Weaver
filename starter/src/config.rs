//! Machine configuration — the physical facts about *your* machine.               DAY 6
//!
//! ```text
//! # machine.cfg
//! steps_per_mm    = 80, 80, 400
//! max_rate_mm_min = 3000, 3000, 600
//! ```
//!
//! YOUR TASK: `parse` and `validate`. Optional — if you're short on time, everything works
//! with `MachineConfig::default()` (edit the numbers below to match your machine).
//! Run: `cargo test config`

use crate::AXES;
use std::fmt;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct MachineConfig {
    /// Motor steps to move each axis 1 mm = (full steps/rev × microstepping) / (mm per motor rev)
    pub steps_per_mm: [f64; AXES],
    /// Maximum speed of each axis, mm/min. G0 moves run at these.
    pub max_rate_mm_min: [f64; AXES],
    /// Maximum acceleration of each axis, mm/s².
    pub max_accel_mm_s2: [f64; AXES],
    /// Cornering tolerance in mm. 0 = full stop at every corner.
    pub junction_deviation_mm: f64,
    /// Max distance between a true arc and its chords, mm.
    pub arc_tolerance_mm: f64,
    /// Length of one time slice sent to the MCU, ms.
    pub segment_ms: f64,
    /// RPM that corresponds to full PWM (255).
    pub spindle_max_rpm: f64,
    /// Seconds to wait after the spindle switches on.
    pub spindle_delay_s: f64,
}

impl Default for MachineConfig {
    fn default() -> Self {
        MachineConfig {
            // 200 step/rev motor, 16x microstepping, GT2 belt on a 20-tooth pulley (40 mm/rev)
            // -> 3200 / 40 = 80 steps/mm. Z: 8 mm-lead screw -> 3200 / 8 = 400 steps/mm.
            steps_per_mm: [80.0, 80.0, 400.0],
            max_rate_mm_min: [3000.0, 3000.0, 600.0],
            max_accel_mm_s2: [500.0, 500.0, 100.0],
            junction_deviation_mm: 0.02,
            arc_tolerance_mm: 0.002,
            segment_ms: 10.0,
            spindle_max_rpm: 10_000.0,
            spindle_delay_s: 0.0,
        }
    }
}

/// `line_no == 0` means "not tied to a specific line" (e.g. a validation error).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigError {
    pub line_no: usize,
    pub msg: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line_no == 0 {
            write!(f, "config: {}", self.msg)
        } else {
            write!(f, "config line {}: {}", self.line_no, self.msg)
        }
    }
}

impl std::error::Error for ConfigError {}

impl MachineConfig {
    /// (Given.) Read and parse a config file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::parse(&text)?)
    }

    /// Start from `MachineConfig::default()` and override every key found.
    /// For each line (`text.lines().enumerate()`, numbers from 1):
    ///   - drop everything after `#` (`raw.split('#').next()`), `.trim()`, skip if empty
    ///   - `line.split_once('=')` -> (key, value); no `=` -> error with that line number
    ///   - `match key.trim()` { "steps_per_mm" => three comma-separated numbers, ...,
    ///                          unknown key => error (a silently ignored typo could wreck a part) }
    /// Finally call `validate()`.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        todo!("Day 6 (optional)")
    }

    /// steps_per_mm, max_rate_mm_min, max_accel_mm_s2 (every axis), arc_tolerance_mm,
    /// segment_ms and spindle_max_rpm must be finite and > 0; junction_deviation_mm and
    /// spindle_delay_s must be >= 0. Error -> `ConfigError { line_no: 0, msg }`.
    pub fn validate(&self) -> Result<(), ConfigError> {
        todo!("Day 6 (optional)")
    }
}

// ======================= TESTS: this is the specification. Make them pass! =======================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(MachineConfig::parse("").unwrap(), MachineConfig::default());
    }

    #[test]
    fn overrides_and_comments() {
        let cfg = MachineConfig::parse(
            "# my machine\nsteps_per_mm = 100, 100, 800  # belts + screw\nsegment_ms=5\n",
        )
        .unwrap();
        assert_eq!(cfg.steps_per_mm, [100.0, 100.0, 800.0]);
        assert_eq!(cfg.segment_ms, 5.0);
        assert_eq!(cfg.max_rate_mm_min, MachineConfig::default().max_rate_mm_min);
    }

    #[test]
    fn unknown_key_is_an_error_with_line_number() {
        let err = MachineConfig::parse("\nstep_per_mm = 1,2,3").unwrap_err();
        assert_eq!(err.line_no, 2);
    }

    #[test]
    fn wrong_number_of_values() {
        assert!(MachineConfig::parse("steps_per_mm = 1, 2").is_err());
    }

    #[test]
    fn zero_steps_per_mm_rejected() {
        assert!(MachineConfig::parse("steps_per_mm = 0, 80, 80").is_err());
    }
}
