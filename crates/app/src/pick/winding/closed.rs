//! Is a mesh surely closed, and which bodies does it have (#9252, #9293)? The gaps
//! up to a tolerance are closed first (`heal`): a T-vertex is no hole. Each body
//! must then be closed, with all its facets outward or all inward. A missing face,
//! a face with a copy of itself, and a body that is there two times all fail.
//!
//! Provenance: the closed, consistently oriented mesh test of `winding` (its
//! sources are named there); our own code, no vendor material.

use super::{BodyWinding, healed, winding_of};
use crate::geometry::Triangle;

/// The closed bodies of `tris`, with the gaps up to `tol` closed; `None` where
/// `tris` is not surely closed, or has no body.
pub(crate) fn closed_bodies(tris: &[Triangle], tol: f64) -> Option<Vec<Vec<Triangle>>> {
    let whole = healed(tris, tol);
    let read = winding_of(&whole.facets);
    if read.bodies.is_empty() || !read.bodies.iter().all(|b| matches!(b, BodyWinding::Outward | BodyWinding::InsideOut)) {
        return None;
    }
    let mut out = vec![Vec::new(); read.bodies.len()];
    for (f, body) in whole.facets.iter().zip(&read.facet_body) {
        // A facet with no body has collapsed: its sides cancel.
        if let Some(b) = body.and_then(|b| out.get_mut(b as usize)) {
            b.push(*f);
        }
    }
    Some(out)
}
