//! Corner spans between two consecutive flat caps of an [`EdgeBreakVolume`]
//! (#5636 inward corners, #5943 outward corners).
//!
//! Provenance: elementary Euclidean halfspace intersections for flat bevel
//! caps; our own design notes, no vendor material consulted.

use crate::geometry::Point3;

use super::edge_volume::{dot, reach, slab, BreakFrame, EdgeBreakVolume, Slab, Span, GAP};

impl EdgeBreakVolume {
    /// The corner between two flat caps that follow each other: past the
    /// end plane of the first and before the start plane of the second,
    /// ending one cap width from the vertex.
    ///
    /// - **Inward corner** (turns toward the tool, #5636): inside the
    ///   section of one cap and not deeper than the chamfer plane of the
    ///   other, so the floor is the higher of the two planes.
    /// - **Outward corner** (turns away from the tool, #5943): inside the
    ///   solid wedge faces of both caps and inside the chamfer of one of
    ///   them, so the union credits down to the lower chamfer plane on a
    ///   drafted (> 90 deg) flared ridge while granting no credit outside
    ///   either wall on a <= 90 deg corner.
    /// - Straight or twisted joints hold no corner span.
    pub(super) fn joint_spans(
        &self,
        first: (Point3, Point3, BreakFrame),
        second: (Point3, Point3, BreakFrame),
        depth: f64,
        top: Point3,
        spans: &mut Vec<Span>,
    ) {
        let off = |o: Point3| {
            let q = top - o;
            [q.x, q.y, q.z]
        };
        let tangent = |a: Point3, b: Point3| {
            let delta = b - a;
            let len = delta.x.hypot(delta.y).hypot(delta.z);
            [delta.x / len, delta.y / len, delta.z / len]
        };
        let (ta, tb) = (tangent(first.0, first.1), tangent(second.0, second.1));
        let ba = dot(tb, first.2.outward);
        let ab = dot(ta, second.2.outward);
        let inward_turn = ba > GAP && ab < -GAP;
        let outward_turn = ba < -GAP && ab > GAP;
        if !inward_turn && !outward_turn {
            return;
        }
        let (p, q) = (off(first.1), off(second.0));
        let half = self.width / 2.0;
        let (Some(past), Some(before)) = (
            slab(dot(p, ta), reach(p, ta), -ta[2], 0.0, self.width),
            slab(dot(q, tb), reach(q, tb), -tb[2], -self.width, 0.0),
        ) else {
            return;
        };
        let inward = |cap: &(Point3, Point3, BreakFrame), min: f64| {
            let r = off(cap.0);
            slab(-dot(r, cap.2.outward), reach(r, cap.2.outward), cap.2.outward[2], min, depth)
        };
        if inward_turn {
            for (own, other) in [(&first, &second), (&second, &first)] {
                let r = off(own.0);
                let (Some(cross), Some(inside), Some(above)) = (
                    slab(dot(r, own.2.across), reach(r, own.2.across), -own.2.across[2], -half, half),
                    inward(own, 0.0),
                    inward(other, f64::NEG_INFINITY),
                ) else {
                    continue;
                };
                push_slabs(&[past, before, cross, inside, above], spans);
            }
            return;
        }
        let spread = half / depth;
        if !spread.is_finite() || spread <= 0.0 {
            return;
        }
        let u = 1.0 / 1.0_f64.hypot(spread);
        let w = spread * u;
        let wedge = |cap: &(Point3, Point3, BreakFrame)| -> Option<[Slab; 2]> {
            let r = off(cap.0);
            let vp = std::array::from_fn(|k| u * cap.2.across[k] + w * cap.2.outward[k]);
            let vn = std::array::from_fn(|k| -u * cap.2.across[k] + w * cap.2.outward[k]);
            let sp = slab(dot(r, vp), reach(r, vp), -vp[2], f64::NEG_INFINITY, 0.0)?;
            let sn = slab(dot(r, vn), reach(r, vn), -vn[2], f64::NEG_INFINITY, 0.0)?;
            Some([sp, sn])
        };
        let (Some(wa), Some(wb)) = (wedge(&first), wedge(&second)) else {
            return;
        };
        for (own, w_own, w_other) in [(&first, wa, wb), (&second, wb, wa)] {
            let Some(inside) = inward(own, 0.0) else {
                continue;
            };
            push_slabs(&[past, before, inside, w_own[0], w_own[1], w_other[0], w_other[1]], spans);
        }
    }
}

fn push_slabs(slabs: &[Slab], spans: &mut Vec<Span>) {
    let bounds = slabs.iter().fold((0.0_f64, f64::INFINITY), |b, s| (b.0.max(s.lo), b.1.min(s.hi)));
    if !(bounds.0.is_finite() && bounds.1.is_finite() && bounds.1 > bounds.0) {
        return;
    }
    let late = slabs.iter().fold(0.0_f64, |w, s| w.max(s.lo + s.lo_error - bounds.0));
    let early = slabs.iter().fold(0.0_f64, |w, s| w.max(bounds.1 - (s.hi - s.hi_error)));
    let span = Span { start: bounds.0 + late, end: bounds.1 - early };
    if span.end > span.start {
        spans.push(span);
    }
}

#[cfg(test)]
mod tests {
    use crate::cl::{BreakFrame, BreakProfile, EdgeBreak, EdgeBreakVolume};
    use crate::geometry::Point3;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn near(actual: Option<f64>, expected: f64) {
        let actual = actual.expect("column intersects declared break");
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn convex_90_corner_credits_union_inside_and_nothing_outside() {
        // Plate corner: material at x <= 0, y <= 0, z <= 0.
        // Edge a along +X at y = 0, edge b along -Y at x = 0.
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let b = EdgeBreak {
            edge: vec![p(-5.0, 0.0, 0.0), p(0.0, 0.0, 0.0), p(0.0, -5.0, 0.0)],
            depth: h,
            slope: 0.0,
            volume: Some(EdgeBreakVolume {
                width: std::f64::consts::SQRT_2,
                frames: vec![
                    BreakFrame { outward: [0.0, h, h], across: [0.0, h, -h] },
                    BreakFrame { outward: [h, 0.0, h], across: [h, 0.0, -h] },
                ],
                profile: BreakProfile::Flat,
            }),
        };
        assert!(b.is_sane());
        // Inside the plate corner: lower of the two chamfer planes (union).
        near(b.floor_below(-0.2, -0.8, 0.0), -0.8);
        near(b.floor_below(-0.8, -0.2, 0.0), -0.8);
        near(b.floor_below(-0.3, -0.3, 0.0), -0.7);
        // Outside both walls (in air or on a lower obstacle below z = 0): zero credit.
        assert_eq!(b.floor_below(0.1, 0.1, 0.0), None);
        assert_eq!(b.floor_below(0.1, 0.1, -0.5), None, "must not grant phantom credit outside a convex corner");
        assert_eq!(b.floor_below(0.2, 0.05, -0.5), None, "must not grant phantom credit past wall b in the corner");
        assert_eq!(b.floor_below(0.2, -0.2, 0.0), None, "must not grant credit outside wall b at top z");
    }

    #[test]
    fn drafted_convex_corner_credits_flared_ridge_down_to_lower_chamfer_plane() {
        // 10-deg outward wall draft (100-deg wedge): top face z = 0, walls
        // flare outward as y <= -z tan(10 deg) and x <= -z tan(10 deg).
        let a40 = 40f64.to_radians();
        let (s40, c40) = (a40.sin(), a40.cos());
        let width = std::f64::consts::SQRT_2;
        let depth = 0.5 * width / 50f64.to_radians().tan();
        let b = EdgeBreak {
            edge: vec![p(-5.0, 0.0, 0.0), p(0.0, 0.0, 0.0), p(0.0, -5.0, 0.0)],
            depth,
            slope: 0.0,
            volume: Some(EdgeBreakVolume {
                width,
                frames: vec![
                    BreakFrame { outward: [0.0, s40, c40], across: [0.0, c40, -s40] },
                    BreakFrame { outward: [s40, 0.0, c40], across: [c40, 0.0, -s40] },
                ],
                profile: BreakProfile::Flat,
            }),
        };
        assert!(b.is_sane());
        // Column on the flared ridge at (0.05, 0.02): top of drafted wall is
        // at z = -0.05 / tan(10 deg) = -0.283564. Both walls enclose it, and
        // chamfer b (x = 0.05) reaches deeper than chamfer a (y = 0.02).
        let top_z = -0.05 / 10f64.to_radians().tan();
        let z_a = -(depth + 0.02 * s40) / c40;
        let z_b = -(depth + 0.05 * s40) / c40;
        assert!(z_b < z_a && z_a < top_z);
        near(b.floor_below(0.05, 0.02, top_z), z_b);
        // Symmetric side of the diagonal: chamfer a is now deeper.
        near(b.floor_below(0.02, 0.05, top_z), z_b);
        // Outside wall b (x = 0.2 > -top_z * tan(10 deg) = 0.05): no credit.
        assert_eq!(b.floor_below(0.2, 0.02, top_z), None);
    }
}
