//! Exact topology of a facet soup for the thread plug (#6374 S5): vertices
//! welded by bit-equal coordinates, the directed-edge map, the closed and
//! consistently wound check, the signed volume (divergence theorem) and the
//! bounding box. Provenance: textbook half-edge bookkeeping.

use std::collections::HashMap;

use super::{PlugCause, PlugError};
use crate::geometry::{Point3, Triangle};

/// The welded facets.
pub(crate) struct Topo {
    pub pos: Vec<Point3>,
    pub tris: Vec<[usize; 3]>,
    /// Directed edge (from, to) to the facet that has it.
    pub edge: HashMap<(usize, usize), usize>,
}

fn key(p: Point3) -> [u64; 3] {
    // -0.0 and 0.0 are one point.
    let k = |v: f64| if v == 0.0 { 0u64 } else { v.to_bits() };
    [k(p.x), k(p.y), k(p.z)]
}

/// Weld `facets` by exact coordinates. `None` for a non-finite vertex.
pub(crate) fn weld(facets: &[Triangle]) -> Option<(Vec<Point3>, Vec<[usize; 3]>)> {
    let mut ids: HashMap<[u64; 3], usize> = HashMap::with_capacity(facets.len());
    let mut pos = Vec::with_capacity(facets.len() / 2 + 3);
    let mut tris = Vec::with_capacity(facets.len());
    for t in facets {
        let mut tri = [0usize; 3];
        for (slot, p) in tri.iter_mut().zip([t.a, t.b, t.c]) {
            if !p.is_finite() {
                return None;
            }
            *slot = *ids.entry(key(p)).or_insert_with(|| {
                pos.push(p);
                pos.len() - 1
            });
        }
        tris.push(tri);
    }
    Some((pos, tris))
}

/// The directed-edge map, or `None` when a facet repeats a vertex or a
/// directed edge is used twice (inconsistent winding, non-manifold).
pub(crate) fn edges(tris: &[[usize; 3]]) -> Option<HashMap<(usize, usize), usize>> {
    let mut edge = HashMap::with_capacity(tris.len() * 3);
    for (i, t) in tris.iter().enumerate() {
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            return None;
        }
        for k in 0..3 {
            if edge.insert((t[k], t[(k + 1) % 3]), i).is_some() {
                return None;
            }
        }
    }
    Some(edge)
}

/// Each directed edge has its reverse: the surface is closed, every edge
/// is used by exactly two facets, and the winding is consistent.
pub(crate) fn closed(edge: &HashMap<(usize, usize), usize>) -> bool {
    edge.keys().all(|&(a, b)| edge.contains_key(&(b, a)))
}

/// True when `facets` form one closed, consistently wound surface.
pub(crate) fn is_closed(facets: &[Triangle]) -> bool {
    match weld(facets) {
        Some((_, tris)) => edges(&tris).is_some_and(|e| closed(&e)),
        None => false,
    }
}

impl Topo {
    /// Weld and check the original facets; refuse an open input.
    pub(crate) fn index(facets: &[Triangle]) -> Result<Topo, PlugError> {
        let (pos, tris) = weld(facets).ok_or(PlugError::all(PlugCause::BadNumber("facet coordinate")))?;
        let edge = edges(&tris).ok_or(PlugError::all(PlugCause::InputNotClosed))?;
        if !closed(&edge) {
            return Err(PlugError::all(PlugCause::InputNotClosed));
        }
        Ok(Topo { pos, tris, edge })
    }
}

/// The axis-aligned bounds of `facets` (`None` when empty).
pub(crate) fn bounds(facets: &[Triangle]) -> Option<(Point3, Point3)> {
    let mut it = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let first = it.next()?;
    Some(it.fold((first, first), |(lo, hi), p| {
        (
            Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)),
            Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z)),
        )
    }))
}

/// The signed volume of a closed surface, about the point `o` (positive
/// when wound outward).
pub(crate) fn signed_volume(facets: &[Triangle], o: Point3) -> f64 {
    facets
        .iter()
        .map(|t| {
            let (a, b, c) = (t.a - o, t.b - o, t.c - o);
            a.dot(b.cross(c))
        })
        .sum::<f64>()
        / 6.0
}
