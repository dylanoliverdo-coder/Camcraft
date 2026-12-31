//! The dense flank proof of a swarf pose (#6021), split out of
//! `stamp_link` at the AGENTS 400-line seam: the flute's column from
//! the ball centre is proved in air at EVERY point, not only at its
//! samples. Samples every half radius alone let a facet edge or vertex
//! stand between two clear samples up to r(1 - cos(asin(1/4))) deeper
//! (0.095 mm for a 3 mm radius) - more than a swarf tolerance.
//!
//! The bound: for a point x between two samples e1 and e2 of a column
//! (a span of length L) and q the nearest mesh point to x, one of the
//! two samples sees q at no more than sqrt(|x - q|^2 + L^2 / 4). So
//! where both samples stand at least `f` from the mesh, every point
//! between them stands at least sqrt(f^2 - L^2 / 4). A span whose
//! bound falls short of the floor is halved until it is proved, a
//! sample is in, or the read budget is spent - and a spent budget
//! fails closed (the pose is not proved), never passes.
//!
//! Provenance: elementary Euclidean geometry (the triangle inequality
//! on the nearest point); our own design notes. No vendor material
//! consulted.

use crate::finishing3d::closest_pt_tri;
use crate::geometry::{Point3, Triangle};

/// The most distance reads one column proof may spend; a column that
/// would need more is not proved.
const MAX_READS: usize = 8192;

/// The distance from `p` to the NEAREST facet, or `cap` when none
/// stands nearer - the read [`column_proved`] needs. A first-hit read
/// that stops at any facet under `cap` is not the nearest and would
/// overstate the air; this one prunes only boxes that cannot win.
pub(super) fn nearest_capped(p: Point3, facets: &[Triangle], boxes: &[[f64; 6]], cap: f64) -> f64 {
    let mut best = cap;
    for (f, bx) in facets.iter().zip(boxes) {
        let gx = (bx[0] - p.x).max(0.0).max(p.x - bx[3]);
        let gy = (bx[1] - p.y).max(0.0).max(p.y - bx[4]);
        let gz = (bx[2] - p.z).max(0.0).max(p.z - bx[5]);
        if (gx * gx + gy * gy + gz * gz).sqrt() >= best {
            continue;
        }
        let q = closest_pt_tri(p, &[f.a, f.b, f.c]);
        let (dx, dy, dz) = (p.x - q.x, p.y - q.y, p.z - q.z);
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        // A NaN read fails closed: it is never taken as air.
        if d.is_nan() {
            best = 0.0;
        } else if d < best {
            best = d;
        }
    }
    best
}

/// Whether `a` is a finite unit axis (|a|^2 within 1e-6 of 1); a proof
/// along any other axis measures the wrong column and fails closed.
pub(super) fn unit_axis(a: [f64; 3]) -> bool {
    let n2 = a[0] * a[0] + a[1] * a[1] + a[2] * a[2];
    n2.is_finite() && (n2 - 1.0).abs() <= 1e-6
}

/// Whether every point `c + s a`, `s` in `[0, exit]`, stands at least
/// `min` from every facet. `read(p, cap)` is the distance from `p` to
/// the mesh, capped at `cap`. The centre (`s = 0`) is a sample: a ball
/// in deeper than the floor has no flank in air either.
pub(super) fn column_proved(
    c: Point3,
    a: [f64; 3],
    min: f64,
    exit: f64,
    read: impl Fn(Point3, f64) -> f64,
) -> bool {
    if !(unit_axis(a) && min.is_finite() && min > 0.0 && exit.is_finite() && exit >= 0.0) {
        return false;
    }
    // The coarse span: half the floor (the old half-radius step), wider
    // only on a long column so the coarse pass stays inside the budget.
    let coarse = (min * 0.5).max(exit / (MAX_READS / 8) as f64).max(1e-3);
    // A read past `cap` proves a whole coarse span on its own.
    let cap = (min * min + coarse * coarse * 0.25).sqrt() * (1.0 + 1e-9);
    let at = |s: f64| read(Point3::new(c.x + a[0] * s, c.y + a[1] * s, c.z + a[2] * s), cap);
    let k = ((exit / coarse).ceil() as usize).max(1);
    if k > MAX_READS / 2 {
        return false;
    }
    let mut reads = k + 1;
    let mut stack: Vec<(f64, f64, f64, f64)> = Vec::new();
    let mut prev = (0.0, at(0.0));
    for j in 1..=k {
        let s = exit * j as f64 / k as f64;
        let next = (s, at(s));
        stack.push((prev.0, prev.1, next.0, next.1));
        prev = next;
        while let Some((sa, fa, sb, fb)) = stack.pop() {
            // Both samples are checked: `min` of a NaN and a number is
            // the number, so a one-sided NaN read must fail closed here.
            if !fa.is_finite() || !fb.is_finite() || fa < min || fb < min {
                return false;
            }
            let f = fa.min(fb);
            let h = (sb - sa) * 0.5;
            if f * f - h * h >= min * min {
                continue;
            }
            reads += 1;
            if reads > MAX_READS {
                return false;
            }
            let sm = sa + h;
            let fm = at(sm);
            stack.push((sa, fa, sm, fm));
            stack.push((sm, fm, sb, fb));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sliver whose tip stands `x` off the Z axis at height `z`,
    /// running away from the axis along +X.
    fn sliver(x: f64, z: f64) -> Triangle {
        Triangle::new(Point3::new(x, 0.0, z), Point3::new(x + 2.0, 0.5, z), Point3::new(x + 2.0, -0.5, z))
    }

    fn proved(facets: &[Triangle]) -> bool {
        let boxes: Vec<[f64; 6]> = facets
            .iter()
            .map(|f| {
                let (a, b, c) = (f.a, f.b, f.c);
                [a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y), a.z.min(b.z).min(c.z),
                 a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y), a.z.max(b.z).max(c.z)]
            })
            .collect();
        column_proved(Point3::ZERO, [0.0, 0.0, 1.0], 2.95, 10.0, |p, cap| nearest_capped(p, facets, &boxes, cap))
    }

    #[test]
    fn a_tip_between_two_clear_samples_is_caught() {
        // r 3, tol 0.05: the coarse step is 1.475, so the samples at Z 0
        // and Z 1.475 both see the tip at 2.99 - clear - yet the column
        // passes it at 2.90, inside the floor.
        assert!(!proved(&[sliver(2.90, 0.7375)]));
        assert!(proved(&[sliver(3.00, 0.7375)]));
    }

    #[test]
    fn the_read_is_the_nearest_facet_not_the_first_under_the_cap() {
        // A facet just under the cap listed first must not hide a
        // nearer one listed after it.
        assert!(!proved(&[sliver(2.97, 0.7375), sliver(2.90, 0.7375)]));
    }

    #[test]
    fn a_one_sided_nan_read_fails_closed() {
        // Every read is deep air but one: `fa.min(NaN)` is `fa`, so the
        // NaN must be caught on its own side, not through the minimum.
        let up = [0.0, 0.0, 1.0];
        assert!(column_proved(Point3::ZERO, up, 1.0, 10.0, |_, _| 100.0));
        assert!(!column_proved(Point3::ZERO, up, 1.0, 10.0, |p, _| if p.z > 4.0 { f64::NAN } else { 100.0 }));
        assert!(!column_proved(Point3::ZERO, up, 1.0, 10.0, |p, _| if p.z < 1e-12 { f64::NAN } else { 100.0 }));
    }

    #[test]
    fn a_non_unit_or_nan_axis_fails_closed() {
        let air = |_: Point3, _: f64| 100.0;
        for a in [[0.0, 0.0, 2.0], [0.0, 0.0, 0.0], [f64::NAN, 0.0, 1.0], [0.0, f64::INFINITY, 0.0]] {
            assert!(!column_proved(Point3::ZERO, a, 1.0, 10.0, air), "{a:?}");
            let b = [-1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
            assert!(!super::super::stamp_link::flank_clear(Point3::ZERO, a, 3.0, 0.05, &[], &[], &b), "{a:?}");
        }
        assert!(unit_axis([0.6, 0.0, 0.8]) && !unit_axis([0.6, 0.0, 0.81]));
    }

    // #6021: a facet the analysis CLAIMS ruled is no proof that the
    // ruling is in air - the analysis accepts a region on a share of its
    // area. Walls stand across both ends of the ruling under a ceiling
    // claimed ruled: the ruled pose (level, into a wall) is stated only
    // with its flank proved, so the stamp falls to the lean law and its
    // ladder and refuses by name - never posts the flank in the wall.
    #[test]
    fn a_ruled_pose_into_a_wall_is_not_stated_as_surface_truth() {
        use super::super::stamp::stamp_axes_ruled;
        use super::super::tilt::AxisControl;
        use crate::cl::{Move, MoveKind, Toolpath};
        use crate::machining2d::GenError;
        let p = Point3::new;
        let c = AxisControl { lead_deg: 15.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
        let mut world = vec![Triangle::new(p(-50.0, -50.0, 6.0), p(50.0, -50.0, 6.0), p(0.0, 50.0, 6.0))];
        for x in [4.5, -4.5] {
            world.push(Triangle::new(p(x, -20.0, -10.0), p(x, 20.0, -10.0), p(x, 0.0, 20.0)));
        }
        let path = Toolpath::new(vec![Move::new(MoveKind::Feed, p(-1.0, 0.0, 0.0), p(1.0, 0.0, 0.0), Some(500.0))]);
        let err = stamp_axes_ruled(&path, &world, 3.0, &c, p(1.0, 0.0, 0.0), &[true, false, false], 0.05)
            .expect_err("a ruling into a wall at both ends leaves no pose, claimed ruled or not");
        let msg = match err {
            GenError::Invalid(m) => m,
            other => panic!("the refusal is a named Invalid, got {other:?}"),
        };
        assert!(msg.contains("swarf pose at move 0"), "{msg}");
    }
}
