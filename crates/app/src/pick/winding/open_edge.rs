//! Is a mesh closed as a whole, and where is it not? (#9328) The winding check
//! asks it of each body, and it calls an edge with more than two facets a
//! fault. Here bodies can touch, share a face or overlap: each of them is
//! closed, so the sum of them is closed too.
//!
//! The mesh is closed when each edge has an even number of facets, and no edge
//! is a fold. Each line through such a mesh goes in and out the same number of
//! times, so no column of the simulation can miss a facet:
//!
//! - **The direction of a facet is not read.** The simulation does not read it,
//!   so a facet that faces the wrong way takes no material away.
//! - **Equal facets are counted in one of two ways for the whole mesh**: each of
//!   them (two bodies can have the same bottom), or one time (a facet that is
//!   there two times is no gap). Each way alone shows a closed surface.
//! - **A fold is an edge with all its facets on the same side.** A sheet with
//!   two sides has two facets on its free edge, but it has no solid behind it.
//!   The two sides can have different diagonals. A needle (a facet with a height
//!   up to the tolerance) shows no fold.
//!
//! - **A facet with the outside on its two sides is a sheet** (#9414, `sheet`),
//!   and so is a place with more facets than closed bodies can have (#9433).
//!   Where closed bodies stand against the gap of a sheet with two sides, no
//!   edge is a fold. Only an edge with more than two facets can hide such a gap.
//!
//! Gaps and T-vertices up to the tolerance are closed first ([`healed`]).
//!
//! Provenance: the boundary of a closed surface is zero, counted by parity;
//! textbook topology (Botsch et al., "Polygon Mesh Processing", A K
//! Peters 2010, ch. 1). Our own code, no vendor material.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use super::{CACHE_CAP, content_key, healed, sheet};
use crate::geometry::{Point3, Triangle};

/// The bits of a corner. `healed` puts the corners of one place on one point.
pub(super) type Key = [u64; 3];

thread_local! {
    static CACHE: RefCell<Vec<(u64, u64, Option<Point3>)>> = const { RefCell::new(Vec::new()) };
}

/// The middle of an edge where the mesh `tris` is not closed, with gaps up to
/// `tol` closed; `None` for a closed mesh. The edge with the lowest place is
/// given, so the answer does not change from run to run. Memoized by content.
#[must_use]
pub fn open_at(tris: &[Triangle], tol: f64) -> Option<Point3> {
    let key = (content_key(tris), tol.to_bits());
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(k, t, _)| (*k, *t) == key) {
            let entry = cache.remove(i);
            cache.push(entry);
            return entry.2;
        }
        let at = read(tris, tol);
        if cache.len() >= CACHE_CAP {
            cache.remove(0);
        }
        cache.push((key.0, key.1, at));
        at
    })
}

/// Two facets on an edge with an angle below this between them are on the same
/// side of it (a sine, 0.06 degrees).
const SAME_SIDE: f64 = 1e-3;

/// The uses of an edge: the count of its facets, if that count is odd with each facet
/// counted and with equal facets counted one time, the side of one facet on it,
/// and whether a facet is on a different side.
struct Uses {
    facets: usize,
    all_odd: bool,
    once_odd: bool,
    side: Option<Point3>,
    solid: bool,
}

/// The direction from the edge `p`..`q` to the corner `far` of its facet,
/// square to the edge, with length 1.
fn side_of(p: Point3, q: Point3, far: Point3) -> Option<Point3> {
    let unit = |v: Point3| {
        let len = v.dot(v).sqrt();
        (len.is_finite() && len > 0.0).then(|| Point3::new(v.x / len, v.y / len, v.z / len))
    };
    let along = unit(q - p)?;
    let to = far - p;
    let t = to.dot(along);
    unit(to - Point3::new(along.x * t, along.y * t, along.z * t))
}

/// A facet with a height up to `tol` on its longest side. It lies in the plane
/// of a neighbour and its side is only rounding, so it shows no fold.
pub(super) fn is_needle(t: &Triangle, tol: f64) -> bool {
    let len2 = |v: Point3| v.dot(v);
    let area = (t.b - t.a).cross(t.c - t.a);
    let longest = len2(t.b - t.a).max(len2(t.c - t.b)).max(len2(t.a - t.c));
    len2(area) <= tol * tol * longest
}

fn same_side(a: Point3, b: Point3) -> bool {
    let off = a.cross(b);
    a.dot(b) > 0.0 && off.dot(off) < SAME_SIDE * SAME_SIDE
}

fn read(tris: &[Triangle], tol: f64) -> Option<Point3> {
    // The weld leaves such a facet out, and nothing says what it closed.
    if let Some(bad) = tris.iter().find(|t| ![t.a, t.b, t.c].iter().all(|p| p.is_finite())) {
        return Some(bad.a);
    }
    let mut facets = healed(tris, tol).facets;
    if facets.is_empty() {
        return Some(tris.first().map_or(Point3::ZERO, |t| t.a));
    }
    let mut seen: HashSet<[Key; 3]> = HashSet::new();
    let mut edges: HashMap<(Key, Key), Uses> = HashMap::new();
    for t in &facets {
        let [a, b, c] = [t.a, t.b, t.c].map(key);
        let mut corners = [a, b, c];
        corners.sort_unstable();
        let new = seen.insert(corners);
        let needle = is_needle(t, tol);
        for (p, q, ends) in [(a, b, (t.a, t.b, t.c)), (b, c, (t.b, t.c, t.a)), (c, a, (t.c, t.a, t.b))] {
            let side = side_of(ends.0, ends.1, ends.2);
            let e = edges.entry((p.min(q), p.max(q))).or_insert(Uses { facets: 0, all_odd: false, once_odd: false, side, solid: false });
            e.facets += 1;
            e.all_odd = !e.all_odd;
            e.once_odd ^= new;
            e.solid |= needle || e.side.zip(side).is_some_and(|(a, b)| !same_side(a, b));
            e.side = e.side.or(side);
        }
    }
    let each_counts = edges.values().all(|e| !e.all_odd);
    let mid = |(p, q): &(Key, Key)| {
        let half = |i: usize| (f64::from_bits(p[i]) + f64::from_bits(q[i])) * 0.5;
        Point3::new(half(0), half(1), half(2))
    };
    let order = |a: &Point3, b: &Point3| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z));
    let gap = edges.iter().filter(|(_, e)| !e.solid || (!each_counts && e.once_odd)).map(|(k, _)| mid(k)).min_by(order);
    if gap.is_some() || edges.values().all(|e| e.facets <= 2) {
        return gap;
    }
    if !each_counts {
        // The mesh is closed with equal facets counted one time: read it so.
        seen.clear();
        facets.retain(|t| {
            let mut corners = [t.a, t.b, t.c].map(key);
            corners.sort_unstable();
            seen.insert(corners)
        });
    }
    sheet::free_on_both_sides(facets, tol)
}

/// A zero has one key: -0.0 and 0.0 are one place.
pub(super) fn key(p: Point3) -> Key {
    [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits())
}

#[cfg(test)]
#[path = "open_edge_tests.rs"]
mod tests;
