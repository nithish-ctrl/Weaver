//! Integration tests: run whole G-code programs through the full pipeline into the simulator.
//! Files in `tests/` can only use the crate's PUBLIC API — like a real user of the library.

use cnc_host::backend::{run_all, SimBackend};
use cnc_host::{compile, MachineConfig, Op};

fn simulate(src: &str) -> SimBackend {
    let cfg = MachineConfig::default();
    let ops = compile(src, &cfg).expect("program should compile");
    let mut sim = SimBackend::new(&cfg);
    run_all(&mut sim, &ops).expect("simulation should pass");
    sim
}

#[test]
fn square_returns_to_origin() {
    let sim = simulate("G21 G90\nG1 X20 F1200\nY20\nX0\nY0\nM2");
    assert_eq!(sim.position_steps(), [0, 0, 0]);
}

#[test]
fn ends_where_the_program_says() {
    let sim = simulate("G1 X12.5 Y-3 Z-1 F600");
    assert_eq!(sim.position_steps(), [1000, -240, -400]);
}

#[test]
fn full_circle_returns_to_start() {
    let sim = simulate("G0 X10 Y0\nG3 X10 Y0 I-10 J0 F1500");
    assert_eq!(sim.position_steps(), [800, 0, 0]);
}

#[test]
fn inch_and_mm_programs_are_identical() {
    let a = compile("G21 G1 X25.4 Y50.8 F254", &MachineConfig::default()).unwrap();
    let b = compile("G20 G1 X1 Y2 F10", &MachineConfig::default()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn step_rates_stay_within_machine_limits() {
    let cfg = MachineConfig::default();
    let sim = simulate("G0 X100 Y50\nG0 X0 Y0\nG1 Z-5 F5000");
    // X/Y: 3000 mm/min * 80 steps/mm / 60 = 4000 steps/s. Z: 600 * 400 / 60 = 4000 steps/s.
    let limit = cfg.max_rate_mm_min[0] * cfg.steps_per_mm[0] / 60.0;
    // per-slice rounding can add one step to a 10 ms slice (= +100 steps/s)
    assert!(sim.max_step_rate() <= limit + 110.0, "{}", sim.max_step_rate());
}

#[test]
fn travel_time_is_physically_sensible() {
    // 100 mm at 50 mm/s takes 2 s cruising, plus a bit extra for accelerating and braking.
    let sim = simulate("G0 X100");
    assert!(sim.elapsed_s() > 2.0 && sim.elapsed_s() < 2.2, "{}", sim.elapsed_s());
}

#[test]
fn spindle_is_switched_off_at_the_end_even_without_m5() {
    let sim = simulate("S5000 M3\nG1 X1 F100");
    assert_eq!(sim.spindle_pwm(), 0);
}

#[test]
fn every_segment_fits_the_wire_format() {
    let ops = compile("G0 X200 Y200 Z-10\nG4 P3", &MachineConfig::default()).unwrap();
    for op in &ops {
        if let Op::Segment(s) = op {
            assert!(s.duration_us <= 500_000);
            let line = op.to_line().unwrap();
            assert!(line.len() < 60, "line too long for the MCU buffer: {line}");
        }
    }
}

#[test]
fn errors_point_at_the_right_line() {
    let err = compile("G21\nG1 X1 F100\nG1 X2 Y(oops", &MachineConfig::default()).unwrap_err();
    assert!(err.to_string().starts_with("line 3"), "{err}");
}
