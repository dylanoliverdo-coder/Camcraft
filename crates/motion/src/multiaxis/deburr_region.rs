//! The excused removal region of a joined multi-axis Deburr span
//! (#5636 inward turns, #5943 outward turns): finite chamfer prisms
//! and corner zones proven as a union by halfspace polygon subtraction.
//!
//! Concave (toward-tool) sub-chains enforce every chamfer plane of the
//! sub-chain on every piece in it (the upper envelope / intersection of
//! the chamfers). Across a convex (away-from-tool) joint, the removal is
//! the union of the two chamfers, and any flared corner ridge between
//! their end planes is bounded by the solid wedge faces of both sides so
//! no obstacle outside either wall is ever excused.
//!
//! Provenance: elementary convex halfspace geometry and our own chamfer
//! model; no vendor material consulted.

use crate::geometry::Point3;

use super::deburr_clear::Near;
use super::deburr_pose::{add, dot, scale, sub, unit};
use super::deburr_station::Turn;
use super::facet_clip::{all_inside, covered_by_union, Plane};

const EPS: f64 = 1e-9;

/// The excused removal region of a joined stretch: optional global
/// `above` halfspaces (used when the whole span is one concave chain)
/// and the convex prism / corner pieces whose union must cover every
/// clipped facet polygon inside the tool sweep.
pub(super) struct BreakRegion {
    above: Vec<Plane>,
    pieces: Vec<Vec<Plane>>,
}

struct SegPlanes {
    p: Point3,
    end: Point3,
    t: Point3,
    chord: f64,
    below: Plane,
    wedge: [Plane; 3],
    section: [Plane; 4],
}

impl BreakRegion {
    pub(super) fn new(s: f64, near: &[Near]) -> Option<Self> {
        let m = near.len();
        if m == 0 {
            return None;
        }
        let mut segs = Vec::with_capacity(m);
        for k in near {
            let (p, end) = k.edge;
            let t = unit(sub(end, p))?;
            let depth = k.cr.depth(s);
            let chord = k.cr.chord(s);
            let spread = 0.5 * chord / depth;
            if ![depth, chord, spread].iter().all(|v| v.is_finite() && *v > 0.0) {
                return None;
            }
            let neg_n = scale(k.cr.n, -1.0);
            let below = Plane { n: neg_n, d: dot(neg_n, p) + depth + EPS };
            // Exact unit outward normals for the two solid wedge faces so
            // EPS stays in millimeters for every wedge angle.
            let u = 1.0 / 1.0_f64.hypot(spread);
            let w = spread * u;
            let n3 = add(scale(k.cr.c, u), scale(k.cr.n, w));
            let n4 = add(scale(k.cr.c, -u), scale(k.cr.n, w));
            let wedge = [
                Plane { n: k.cr.n, d: dot(k.cr.n, p) + EPS },
                Plane { n: n3, d: dot(n3, p) + EPS },
                Plane { n: n4, d: dot(n4, p) + EPS },
            ];
            let section = [below, wedge[0], wedge[1], wedge[2]];
            segs.push(SegPlanes { p, end, t, chord, below, wedge, section });
        }

        // Partition segments into maximal concave sub-chains connected by
        // Toward or Straight joints (breaking at None and Away joints).
        let group = concave_groups(near);
        let single_chain = group.iter().all(|&g| g == group[0]);
        let mut chain_members: Vec<Vec<usize>> = vec![Vec::new(); m];
        for (i, &g) in group.iter().enumerate() {
            chain_members[g].push(i);
        }

        let extra_above = |idx: usize, skip_a: usize, skip_b: usize, out: &mut Vec<Plane>| {
            if single_chain {
                return;
            }
            let members = &chain_members[group[idx]];
            if members.len() <= 1 {
                return;
            }
            for &other in members {
                if other != skip_a && other != skip_b {
                    out.push(segs[other].below);
                }
            }
        };

        let mut pieces = Vec::with_capacity(m * 3);
        for (i, seg) in segs.iter().enumerate() {
            let neg_t = scale(seg.t, -1.0);
            let mut prism = Vec::with_capacity(6);
            prism.extend_from_slice(&seg.section);
            prism.push(Plane { n: neg_t, d: dot(neg_t, seg.p) + EPS });
            prism.push(Plane { n: seg.t, d: dot(seg.t, seg.end) + EPS });
            extra_above(i, i, i, &mut prism);
            pieces.push(prism);
        }

        // Each joined corner ends one chord from the vertex, as the declared
        // cap does (`cl::EdgeBreakVolume`), so a sharp reversal has no tongue.
        if m >= 2 {
            for (i, k) in near.iter().enumerate() {
                let Some(turn) = k.joint else { continue };
                let j = (i + 1) % m;
                let (sa, sb) = (&segs[i], &segs[j]);
                let far = sa.chord.max(sb.chord) + EPS;
                let neg_ta = scale(sa.t, -1.0);
                let neg_tb = scale(sb.t, -1.0);
                let slab = [
                    Plane { n: neg_ta, d: dot(neg_ta, sa.end) + EPS },
                    Plane { n: sa.t, d: dot(sa.t, sa.end) + far },
                    Plane { n: sb.t, d: dot(sb.t, sb.p) + EPS },
                    Plane { n: neg_tb, d: dot(neg_tb, sb.p) + far },
                ];
                match turn {
                    Turn::Toward | Turn::Straight => {
                        for (own, other) in [(i, j), (j, i)] {
                            let mut corner = Vec::with_capacity(9);
                            corner.extend_from_slice(&segs[own].section);
                            corner.extend_from_slice(&slab);
                            if !single_chain {
                                corner.push(segs[other].below);
                                extra_above(own, own, other, &mut corner);
                            }
                            pieces.push(corner);
                        }
                    }
                    Turn::Away => {
                        // Outward corner: union of the two chamfers clipped by
                        // both solid wedge faces. Empty for <= 90-deg wedges
                        // (excuses no air or obstacle outside either wall) and
                        // covers the flared corner ridge for drafted > 90-deg
                        // wedges down to the lower chamfer plane.
                        for (own, other) in [(i, j), (j, i)] {
                            let mut corner = Vec::with_capacity(11);
                            corner.extend_from_slice(&segs[own].section);
                            corner.extend_from_slice(&segs[other].wedge);
                            corner.extend_from_slice(&slab);
                            extra_above(own, own, own, &mut corner);
                            pieces.push(corner);
                        }
                    }
                }
            }
        }

        let above = if single_chain { segs.iter().map(|s| s.below).collect() } else { Vec::new() };
        Some(Self { above, pieces })
    }

    pub(super) fn covers(&self, poly: &[Point3]) -> bool {
        (self.above.is_empty() || all_inside(poly, &self.above) == Some(true)) && covered_by_union(poly, &self.pieces)
    }
}

/// Connected-component root index for each entry of `near`, joining
/// consecutive segments across `Toward` and `Straight` joints only.
fn concave_groups(near: &[Near]) -> Vec<usize> {
    let m = near.len();
    let mut parent: Vec<usize> = (0..m).collect();
    let find = |p: &mut [usize], mut x: usize| {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    };
    if m >= 2 {
        for (i, k) in near.iter().enumerate() {
            if matches!(k.joint, Some(Turn::Toward | Turn::Straight)) {
                let ra = find(&mut parent, i);
                let rb = find(&mut parent, (i + 1) % m);
                if ra != rb {
                    parent[rb] = ra;
                }
            }
        }
    }
    (0..m).map(|i| find(&mut parent, i)).collect()
}
