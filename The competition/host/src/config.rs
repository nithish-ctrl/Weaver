//! Machine configuration — the physical facts about *your* machine.
//!
//! The software can't know how many motor steps make a millimetre or how hard a motor can
//! accelerate before it skips. You measure / calculate those and put them in a file like:
//!
//! ```text
//! # machine.cfg
//! steps_per_mm    = 80, 80, 400
//! max_rate_mm_min = 3000, 3000, 600
//! ```

use crate::AXES;
use std::fmt;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct MachineConfig {
    /// Motor steps needed to move each axis by 1 mm.
    /// = (full steps per rev × microstepping) / (mm travelled per motor rev)
    pub steps_per_mm: [f64; AXES],
    /// Maximum speed of each axis in mm/min. G0 (rapid) moves run at these.
    pub max_rate_mm_min: [f64; AXES],
    /// Maximum acceleration of each axis in mm/s².
    pub max_accel_mm_s2: [f64; AXES],
    /// How far (mm) the path may "cut the corner" when not stopping at a corner.
    /// Bigger = faster cornering. 0 = come to a full stop at every corner (exact stop).
    pub junction_deviation_mm: f64,
    /// Maximum distance (mm) between a true arc and the straight chords we replace it with.
    pub arc_tolerance_mm: f64,
    /// Length of one time slice sent to the MCU, in milliseconds.
    pub segment_ms: f64,
    /// RPM that corresponds to full PWM (255). S values are scaled against this.
    pub spindle_max_rpm: f64,
    /// Seconds to wait after the spindle is switched on, so it reaches speed before cutting.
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
    /// Read and parse a config file. Keys you leave out keep their default value.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::parse(&text)?)
    }

    /// Parse `key = value` lines. `#` starts a comment. Unknown keys are an error
    /// (a typo like `step_per_mm` silently ignored could wreck a part).
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let mut cfg = MachineConfig::default();

        for (idx, raw) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let err = |msg: String| ConfigError { line_no, msg };
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| err("expected `key = value`".to_string()))?;
            let (key, value) = (key.trim(), value.trim());

            match key {
                "steps_per_mm" => cfg.steps_per_mm = parse_triple(value).map_err(err)?,
                "max_rate_mm_min" => cfg.max_rate_mm_min = parse_triple(value).map_err(err)?,
                "max_accel_mm_s2" => cfg.max_accel_mm_s2 = parse_triple(value).map_err(err)?,
                "junction_deviation_mm" => cfg.junction_deviation_mm = parse_num(value).map_err(err)?,
                "arc_tolerance_mm" => cfg.arc_tolerance_mm = parse_num(value).map_err(err)?,
                "segment_ms" => cfg.segment_ms = parse_num(value).map_err(err)?,
                "spindle_max_rpm" => cfg.spindle_max_rpm = parse_num(value).map_err(err)?,
                "spindle_delay_s" => cfg.spindle_delay_s = parse_num(value).map_err(err)?,
                other => return Err(err(format!("unknown key `{other}`"))),
            }
        }

        cfg.validate()?;
        Ok(cfg)
    }

    /// Catch values that would cause division by zero or nonsense later on.
    pub fn validate(&self) -> Result<(), ConfigError> {
        fn positive(name: &str, v: f64) -> Result<(), ConfigError> {
            if v > 0.0 && v.is_finite() {
                Ok(())
            } else {
                Err(ConfigError { line_no: 0, msg: format!("{name} must be > 0 (got {v})") })
            }
        }
        for a in 0..AXES {
            positive("steps_per_mm", self.steps_per_mm[a])?;
            positive("max_rate_mm_min", self.max_rate_mm_min[a])?;
            positive("max_accel_mm_s2", self.max_accel_mm_s2[a])?;
        }
        positive("arc_tolerance_mm", self.arc_tolerance_mm)?;
        positive("segment_ms", self.segment_ms)?;
        positive("spindle_max_rpm", self.spindle_max_rpm)?;
        if self.junction_deviation_mm < 0.0 || self.spindle_delay_s < 0.0 {
            return Err(ConfigError {
                line_no: 0,
                msg: "junction_deviation_mm and spindle_delay_s must be >= 0".into(),
            });
        }
        Ok(())
    }
}

fn parse_num(s: &str) -> Result<f64, String> {
    s.parse::<f64>().map_err(|_| format!("`{s}` is not a number"))
}

fn parse_triple(s: &str) -> Result<[f64; AXES], String> {
    let parts: Vec<&str> = s.split(',').map(str::trim).collect();
    if parts.len() != AXES {
        return Err(format!("expected {AXES} comma-separated numbers, got `{s}`"));
    }
    let mut out = [0.0; AXES];
    for (slot, part) in out.iter_mut().zip(parts) {
        *slot = parse_num(part)?;
    }
    Ok(out)
}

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
