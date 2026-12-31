//! The gaps of a mesh, closed for a reading of its winding (#9200). A mesh
//! with every facet wound the right way reads as an open shell when one
//! corner is a little off, or when two facets divide one edge in a different
//! way (a T-vertex). Here the corners weld at a wider tolerance, and an edge
//! with no partner is split at the corners that lie on it. Then the edges
//! pair, and `winding_of` tells the side. Nothing here turns a facet, and the
//! geometry of the user stays as it is.
//!
//! Provenance: the vertex weld and the edge split are textbook mesh repair
//! (Botsch et al., "Polygon Mesh Processing", A K Peters 2010, ch. 8). Our
//! own code, no vendor material.

use std::collections::HashMap;

use super::weld::Welder;
use crate::geometry::{Point3, Triangle};

/// The most edges with no partner that are split. A mesh with more of them is
/// broken as a whole, and it stays open.
const MOST_LOOSE: usize = 20_000;

/// A mesh with its gaps closed.
#[derive(Debug, Default)]
pub struct Healed {
    pub facets: Vec<Triangle>,
    /// For each facet, the index of the facet that it comes from.
    pub of: Vec<u32>,
}

/// `tris` with the corners within `tol` on one point, and each edge with no
/// partner split at the loose corners within `tol` of it. A facet that
/// collapses is left out: its sides cancel.
#[must_use]
pub fn healed(tris: &[Triangle], tol: f64) -> Healed {
    let mut welder = Welder::with(tol);
    let keys: Vec<(u32, [u32; 3])> = (0u32..)
        .zip(tris)
        .filter_map(|(i, t)| Some((i, welder.corners(t)?)))
        .filter(|(_, [a, b, c])| a != b && b != c && c != a)
        .collect();
    // Edge use: from the low id to the high id is +1, back is -1.
    let mut uses: HashMap<(u32, u32), i64> = HashMap::new();
    for (_, [a, b, c]) in &keys {
        for (p, q) in [(*a, *b), (*b, *c), (*c, *a)] {
            let n = uses.entry((p.min(q), p.max(q))).or_default();
            *n = n.saturating_add(if p < q { 1 } else { -1 });
        }
    }
    let at = |v: u32| welder.pts.get(v as usize).map(|p| Point3::new(p[0], p[1], p[2]));
    let splits = splits(&uses, &at, tol);
    let mut out = Healed::default();
    for (i, [a, b, c]) in keys {
        let mut ring = Vec::with_capacity(3);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            ring.push(p);
            let Some(on) = splits.get(&(p.min(q), p.max(q))) else { continue };
            if p < q {
                ring.extend(on);
            } else {
                ring.extend(on.iter().rev());
            }
        }
        let mut ids = ring.clone();
        ids.sort_unstable();
        ids.dedup();
        // A needle: a corner lies on the side across from it.
        if ids.len() < ring.len() {
            continue;
        }
        let Some(pts) = ring.iter().map(|v| at(*v)).collect::<Option<Vec<_>>>() else { continue };
        if let [a, b, c] = pts[..] {
            out.facets.push(Triangle::new(a, b, c));
            out.of.push(i);
            continue;
        }
        // A fan about the middle: no piece of it is flat on a side.
        let (Some(a), Some(b), Some(c)) = (at(a), at(b), at(c)) else { continue };
        let third = |a: f64, b: f64, c: f64| (a + b + c) / 3.0;
        let mid = Point3::new(third(a.x, b.x, c.x), third(a.y, b.y, c.y), third(a.z, b.z, c.z));
        for (p, q) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            out.facets.push(Triangle::new(*p, *q, mid));
            out.of.push(i);
        }
    }
    out
}

/// The corners that split each edge with no partner, from its low id to its
/// high id. Only the ends of other such edges count.
fn splits(
    uses: &HashMap<(u32, u32), i64>,
    at: &impl Fn(u32) -> Option<Point3>,
    tol: f64,
) -> HashMap<(u32, u32), Vec<u32>> {
    let loose: Vec<(u32, u32)> = uses.iter().filter(|(_, n)| **n != 0).map(|(k, _)| *k).collect();
    if loose.len() > MOST_LOOSE {
        return HashMap::new();
    }
    let mut ends: Vec<u32> = loose.iter().flat_map(|(p, q)| [*p, *q]).collect();
    ends.sort_unstable();
    ends.dedup();
    let mut ends: Vec<(u32, Point3)> = ends.into_iter().filter_map(|v| Some((v, at(v)?))).collect();
    ends.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let mut out = HashMap::new();
    for (p, q) in loose {
        let (Some(a), Some(b)) = (at(p), at(q)) else { continue };
        let d = b - a;
        let from = ends.partition_point(|(_, v)| v.x < a.x.min(b.x) - tol);
        let mut on: Vec<(f64, u32)> = ends
            .iter()
            .skip(from)
            .take_while(|(_, v)| v.x <= a.x.max(b.x) + tol)
            .filter(|(id, _)| *id != p && *id != q)
            .filter_map(|(id, v)| {
                let s = (*v - a).dot(d) / d.dot(d);
                let off = *v - Point3::new(a.x + d.x * s, a.y + d.y * s, a.z + d.z * s);
                (s > 0.0 && s < 1.0 && off.dot(off) <= tol * tol).then_some((s, *id))
            })
            .collect();
        if !on.is_empty() {
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            out.insert((p, q), on.into_iter().map(|(_, id)| id).collect());
        }
    }
    out
}
