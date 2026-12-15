//! The TWISTED ruling of the swarf kinds (#5793). A ruled surface that
//! is not developable - a hyperbolic paraboloid, a helicoid, the side
//! of a lofted blade whose sections turn - has no vanishing principal
//! curvature: its Gaussian curvature is negative, and the two principal
//! curvatures stand on opposite signs. The straight line through a
//! point of such a surface is an ASYMPTOTIC direction: the normal
//! curvature `d^T S d` is zero along it, and the direction lies between
//! the two principal directions, at `tan^2(psi) = -k1/k2` off the
//! first. A saddle point has two of them; this reader returns both and
//! [`standing`] names the one the swarf pose takes.
//!
//! Along an asymptotic line the normal turns about the line at the rate
//! `sqrt(-K)` (the Beltrami-Enneper theorem). A cylinder of radius `r`
//! laid on the ruling therefore stands tangent at one point only. The
//! ruling itself lies on the cylinder, but at a point of it where the
//! normal has turned by `phi` the tangent plane cuts the cylinder's
//! circle: its nearest point stands `r cos phi` from the axis, so the
//! flank is `r(1 - cos phi)` in the surface on one side of the ruling.
//! [`flank_error`] is that reading - the error of a flank offset from
//! one point of the ruling.
//!
//! Provenance: asymptotic directions, Euler's formula for the normal
//! curvature and the Beltrami-Enneper theorem are textbook differential
//! geometry (do Carmo, "Differential Geometry of Curves and Surfaces").
//! The error of a cylindrical cutter offset from one point of a
//! non-developable ruling is the subject of the published flank-milling
//! literature (Liu, "Five-axis NC cylindrical milling of sculptured
//! surfaces", Computer-Aided Design 27, 1995; Redonnet, Rubio, Dessein,
//! "Side milling of ruled surfaces: optimum positioning of the milling
//! cutter and calculation of interference", International Journal of
//! Advanced Manufacturing Technology 14, 1998); the closed form used
//! here is the elementary geometry above, derived in our own design
//! notes. No vendor material consulted.

use crate::geometry::Point3;

use super::curv::{plane_basis, s_mul, Op};

/// A facet is a saddle for this law when its smaller principal
/// curvature is at least this fraction of its larger one and of the
/// opposite sign. Under it the facet is developable to the fit's
/// precision, and [`super::ruling`] reads it by its vanishing
/// principal curvature, as it always did.
const RATIO_SADDLE: f64 = 0.1;

/// The two asymptotic directions of one saddle facet (unit, in the
/// facet plane), and the rate the normal turns about either (rad/mm).
#[derive(Clone, Copy, Debug)]
pub(super) struct Saddle {
    pub(super) dirs: [Point3; 2],
    pub(super) rate: f64,
}

/// Read the asymptotic pair of a facet's shape operator. `None` when
/// the facet is not a saddle: elliptic (a dome), parabolic (a
/// developable surface), flat, or a fit that says nothing finite.
/// `k_flat` is the curvature under which a facet is flat for the law.
pub(super) fn saddle(o: &Op, k_flat: f64) -> Option<Saddle> {
    let (e1, e2) = plane_basis(o.n);
    let s11 = s_mul(&o.s, e1).dot(e1);
    let s12 = s_mul(&o.s, e1).dot(e2);
    let s22 = s_mul(&o.s, e2).dot(e2);
    let (tr, det) = (s11 + s22, s11 * s22 - s12 * s12);
    let disc = ((tr * tr) / 4.0 - det).max(0.0).sqrt();
    let (k1, k2) = (tr / 2.0 + disc, tr / 2.0 - disc);
    if !(k1.is_finite() && k2.is_finite()) {
        return None;
    }
    let (big, small) = (k1.abs().max(k2.abs()), k1.abs().min(k2.abs()));
    // k1 >= k2 by construction: a saddle has k1 > 0 > k2.
    if !(k1 > 0.0 && k2 < 0.0) || big <= k_flat || small < RATIO_SADDLE * big {
        return None;
    }
    // The first principal direction in (e1, e2) coordinates: the
    // better conditioned of the two rows of (S - k1 I) v = 0.
    let (ax, ay) = (s12, k1 - s11);
    let (bx, by) = (k1 - s22, s12);
    let (px, py) = if ax * ax + ay * ay >= bx * bx + by * by { (ax, ay) } else { (bx, by) };
    let pl = (px * px + py * py).sqrt();
    if !(pl.is_finite() && pl > 0.0) {
        return None;
    }
    let (px, py) = (px / pl, py / pl);
    // Euler: kn(psi) = k1 cos^2 + k2 sin^2 = 0 at
    // (cos, sin) ~ (sqrt(-k2), +-sqrt(k1)).
    let (c, s) = ((-k2).sqrt(), k1.sqrt());
    let l = (c * c + s * s).sqrt();
    let (c, s) = (c / l, s / l);
    let world = |sign: f64| -> Point3 {
        // c * p1 + sign * s * p2, with p2 = (-py, px).
        let (u, v) = (c * px - sign * s * py, c * py + sign * s * px);
        Point3::new(e1.x * u + e2.x * v, e1.y * u + e2.y * v, e1.z * u + e2.z * v)
    };
    let dirs = [world(1.0), world(-1.0)];
    if !dirs.iter().all(|d| d.is_finite()) {
        return None;
    }
    Some(Saddle { dirs, rate: (-k1 * k2).sqrt() })
}

/// The asymptotic direction a swarf tool lies on: of the two, the one
/// that STANDS with the flank (the larger `|z|`: the straight line that
/// runs from the bottom edge of a blade to its top edge), pointed up.
/// A tool on the other line of a standing blade lies level across it,
/// outside every tilt cone a blade is cut in. On a tie (a level saddle,
/// both lines equally steep) the first is taken; the pose is proved by
/// the flank law either way ([`super::stamp_twist`]).
pub(super) fn standing(s: &Saddle) -> [f64; 3] {
    let d = if s.dirs[1].z.abs() > s.dirs[0].z.abs() { s.dirs[1] } else { s.dirs[0] };
    if d.z < 0.0 {
        [-d.x, -d.y, -d.z]
    } else {
        [d.x, d.y, d.z]
    }
}

/// The error of a flank of radius `r`, offset from one point, that lies
/// on `len` of a ruling whose normal turns at `rate` (rad/mm): `r(1 - cos
/// phi)` with `phi = rate * len`, held at a quarter turn (past it the
/// flank is simply in the part by its radius). Not finite input reads
/// as the whole radius - the pessimistic reading, never a small one.
pub(super) fn flank_error(r: f64, rate: f64, len: f64) -> f64 {
    let phi = rate * len;
    if !(phi.is_finite() && r.is_finite()) {
        return r.abs();
    }
    r * (1.0 - phi.abs().min(std::f64::consts::FRAC_PI_2).cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(s: [f64; 6]) -> Op {
        Op { s, n: Point3::new(0.0, 0.0, 1.0), kmax2: 0.0, kmin2: 0.0 }
    }

    // z = x*y/c at the origin: S = [[0, 1/c], [1/c, 0]] in (x, y). The
    // straight lines of this hyperbolic paraboloid are the x and y
    // axes, and the normal turns about them at 1/c.
    #[test]
    fn the_asymptotes_of_a_hyperbolic_paraboloid_are_its_rulings() {
        let c = 25.0;
        let sd = saddle(&op([0.0, 0.0, 0.0, 1.0 / c, 0.0, 0.0]), 1e-4).expect("a saddle");
        assert!((sd.rate - 1.0 / c).abs() < 1e-12, "rate {}", sd.rate);
        for d in sd.dirs {
            let on_axis = d.x.abs().max(d.y.abs());
            assert!((on_axis - 1.0).abs() < 1e-12 && d.z.abs() < 1e-12, "{d:?} is no ruling");
            let sd3 = s_mul(&[0.0, 0.0, 0.0, 1.0 / c, 0.0, 0.0], d);
            assert!(sd3.dot(d).abs() < 1e-15, "the normal curvature along {d:?} is not zero");
        }
        assert!(sd.dirs[0].dot(sd.dirs[1]).abs() < 1e-12, "the two rulings are one");
    }

    #[test]
    fn a_dome_a_tube_and_a_plane_hold_no_asymptote() {
        // S entries: [a, b, c, d, e, f] = diag(a, b, c) + off-diagonals.
        assert!(saddle(&op([0.05, 0.05, 0.0, 0.0, 0.0, 0.0]), 1e-4).is_none(), "a dome");
        assert!(saddle(&op([0.05, 0.0, 0.0, 0.0, 0.0, 0.0]), 1e-4).is_none(), "a tube");
        assert!(saddle(&op([0.05, -0.001, 0.0, 0.0, 0.0, 0.0]), 1e-4).is_none(), "a near-tube");
        assert!(saddle(&op([0.0; 6]), 1e-4).is_none(), "a plane");
        assert!(saddle(&op([f64::NAN; 6]), 1e-4).is_none(), "a fit that is not finite");
    }

    #[test]
    fn the_standing_line_points_up_and_the_error_is_the_published_one() {
        let lean = Point3::new(0.6, 0.0, -0.8);
        let s = Saddle { dirs: [Point3::new(0.0, 1.0, 0.0), lean], rate: 0.01 };
        assert_eq!(standing(&s), [-0.6, 0.0, 0.8]);
        let e = flank_error(3.0, 0.01, 20.0);
        assert!((e - 3.0 * (1.0 - 0.2f64.cos())).abs() < 1e-15);
        assert_eq!(flank_error(3.0, 0.0, 20.0), 0.0);
        assert_eq!(flank_error(3.0, f64::NAN, 20.0), 3.0);
        assert!((flank_error(3.0, 1.0, 100.0) - 3.0).abs() < 1e-12);
    }
}
