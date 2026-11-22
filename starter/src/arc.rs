//! Arcs (G2/G3) -> many short straight lines ("chords").                          DAY 3
//!
//! Every controller turns arcs into short lines. The question is how short: we want the
//! chord never to stray more than `tolerance` from the true circle.
//!
//! ```text
//!   max error (sagitta) of a chord spanning angle θ on radius r:   s = r · (1 − cos(θ/2))
//!   solve for θ with s = tolerance:                                θ = 2 · acos(1 − tol / r)
//! ```
//!
//! YOUR TASK: `linearize_arc`.   Run: `cargo test arc`

use crate::interpreter::Plane;
use crate::Vec3;
use std::f64::consts::TAU;

/// Points along the arc, **excluding** the start point and **including** `end` exactly.
/// The axis perpendicular to `plane` moves linearly from start to end (helix).
///
/// Algorithm:
/// 1. `let (a0, a1, lin) = plane.axes();` — work in the plane's 2D coordinates.
/// 2. Vectors centre->start and centre->end; radius = length of centre->start (`f64::hypot`).
/// 3. Angles with `y.atan2(x)`. They're in (−π, π], so `sweep = end_angle − start_angle`
///    may have the wrong sign. Fix it:
///      clockwise:  sweep must be negative — if it's >= −ε, subtract 2π
///      ccw:        sweep must be positive — if it's <= ε, add 2π
///    (ε ≈ 5e-7. Start == end gives sweep ≈ 0, which correctly becomes a full circle.)
/// 4. Max angle per segment from the formula above (if tolerance >= radius, just use π/2).
///    `n = ceil(|sweep| / max_angle)`, at least 1.
/// 5. For k in 1..=n: the last point is exactly `end` (no rounding drift!). Others:
///      angle = start_angle + sweep · k/n
///      p[a0] = centre[a0] + r·cos(angle),  p[a1] = centre[a1] + r·sin(angle)
///      p[lin] = start[lin] + (end[lin] − start[lin]) · k/n
///    Start each point as a copy of `start` so nothing is left uninitialised.
pub fn linearize_arc(
    start: Vec3,
    end: Vec3,
    center: Vec3,
    clockwise: bool,
    plane: Plane,
    tolerance: f64,
) -> Vec<Vec3> {
    todo!("Day 3: arcs to chords")
}

// ======================= TESTS: this is the specification. Make them pass! =======================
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
