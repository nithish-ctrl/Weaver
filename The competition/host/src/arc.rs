//! Arcs (G2/G3) -> many short straight lines ("chords").
//!
//! Motors only know how to do straight-ish things, so every controller (GRBL, Marlin,
//! LinuxCNC...) turns arcs into short lines. The only question is how short. We choose the
//! segment angle so the chord never strays more than `tolerance` from the true circle:
//!
//! ```text
//!   sagitta (max error) of a chord spanning angle θ on radius r:   s = r · (1 − cos(θ/2))
//!   solve for θ with s = tolerance:                                θ = 2 · acos(1 − tol / r)
//! ```

use crate::interpreter::Plane;
use crate::Vec3;
use std::f64::consts::TAU;

/// Below this angle (radians) we treat start == end as a full circle. Same idea as GRBL.
const ANGLE_EPSILON: f64 = 5e-7;

/// Points along the arc, **excluding** the start point and **including** `end` exactly.
/// The axis perpendicular to `plane` moves linearly from start to end (helix).
pub fn linearize_arc(
    start: Vec3,
    end: Vec3,
    center: Vec3,
    clockwise: bool,
    plane: Plane,
    tolerance: f64,
) -> Vec<Vec3> {
    let (a0, a1, lin) = plane.axes();

    // Vectors from the centre to the start and to the end, in the plane.
    let (s0, s1) = (start[a0] - center[a0], start[a1] - center[a1]);
    let (e0, e1) = (end[a0] - center[a0], end[a1] - center[a1]);
    let radius = s0.hypot(s1);

    let angle_start = s1.atan2(s0);
    let angle_end = e1.atan2(e0);

    // atan2 gives angles in (-π, π]. Turn the difference into the sweep we actually travel:
    // negative for clockwise, positive for counter-clockwise, never zero (zero = full circle).
    let mut sweep = angle_end - angle_start;
    if clockwise {
        if sweep >= -ANGLE_EPSILON {
            sweep -= TAU;
        }
    } else if sweep <= ANGLE_EPSILON {
        sweep += TAU;
    }

    let max_step = if tolerance < radius {
        2.0 * (1.0 - tolerance / radius).acos()
    } else {
        std::f64::consts::FRAC_PI_2 // tiny arc: a few segments is plenty
    };
    let n = ((sweep.abs() / max_step).ceil() as usize).max(1);

    let mut points = Vec::with_capacity(n);
    for k in 1..=n {
        if k == n {
            points.push(end); // land exactly on the programmed end point, no drift
            break;
        }
        let frac = k as f64 / n as f64;
        let angle = angle_start + sweep * frac;
        let mut p = start;
        p[a0] = center[a0] + radius * angle.cos();
        p[a1] = center[a1] + radius * angle.sin();
        p[lin] = start[lin] + (end[lin] - start[lin]) * frac;
        points.push(p);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: Vec3, b: Vec3) -> f64 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    #[test]
    fn quarter_circle_ccw_stays_on_the_circle() {
        let pts = linearize_arc([10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0; 3], false, Plane::XY, 0.01);
        assert!(pts.len() > 4);
        assert_eq!(*pts.last().unwrap(), [0.0, 10.0, 0.0]);
        for p in &pts {
            assert!((dist(*p, [0.0; 3]) - 10.0).abs() < 1e-9);
            assert!(p[0] >= -1e-9 && p[1] >= -1e-9, "CCW from +X to +Y stays in quadrant 1: {p:?}");
        }
    }

    #[test]
    fn same_start_and_end_is_a_full_circle() {
        let pts = linearize_arc([10.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0; 3], true, Plane::XY, 0.01);
        // a full circle must visit all four quadrants
        assert!(pts.iter().any(|p| p[1] < -9.0));
        assert!(pts.iter().any(|p| p[0] < -9.0));
        assert!(pts.iter().any(|p| p[1] > 9.0));
    }

    #[test]
    fn clockwise_goes_the_other_way() {
        // CW from +X to +Y is the long way round: 270°, through -Y.
        let pts = linearize_arc([10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0; 3], true, Plane::XY, 0.01);
        assert!(pts.iter().any(|p| p[1] < -9.0));
    }

    #[test]
    fn chord_error_respects_tolerance() {
        let tol = 0.01;
        let start = [20.0, 0.0, 0.0];
        let pts = linearize_arc(start, start, [0.0; 3], false, Plane::XY, tol);
        let mut prev = start;
        for p in pts {
            let mid = [(prev[0] + p[0]) / 2.0, (prev[1] + p[1]) / 2.0, 0.0];
            let sagitta = 20.0 - dist(mid, [0.0; 3]);
            assert!(sagitta <= tol + 1e-9, "sagitta {sagitta} > {tol}");
            prev = p;
        }
    }

    #[test]
    fn helix_moves_z_linearly() {
        let pts = linearize_arc([10.0, 0.0, 0.0], [10.0, 0.0, -2.0], [0.0; 3], false, Plane::XY, 0.01);
        assert_eq!(pts.last().unwrap()[2], -2.0);
        let mut prev_z = 0.0;
        for p in &pts {
            assert!(p[2] <= prev_z + 1e-12);
            prev_z = p[2];
        }
    }

    #[test]
    fn g18_plane_uses_z_and_x() {
        // In the ZX plane, Y is the perpendicular axis and must not change.
        let pts = linearize_arc([10.0, 3.0, 0.0], [0.0, 3.0, 10.0], [0.0, 3.0, 0.0], true, Plane::ZX, 0.01);
        for p in &pts {
            assert_eq!(p[1], 3.0);
            assert!((p[0].hypot(p[2]) - 10.0).abs() < 1e-9);
        }
    }
}
