//! A surface with nothing behind it (#9034, #9146). Some exporters write
//! each facet two times, one time in each winding. The edges of such a mesh
//! pair up, so [`FixtureMesh::build`] takes it as closed, but each ray
//! crosses the two copies and every point reads as outside: the solid is
//! empty. The second copy need not reuse the same corners: it can split a
//! face on the other diagonal, or be 0.001 mm smaller.
//!
//! Provenance: our own design on the inside test of `ray`. No vendor
//! material.
//!
//! ## The law here
//!
//! - **A facet that is drawn in the two windings, with nothing solid on
//!   either side, is a sheet** (#9034).
//! - **A shell with nothing solid at most of its area is a sheet**, with or
//!   without a second copy of its corners (#9146). One facet does not
//!   decide that: the steel under a facet beside a sharp edge of a sound
//!   solid can be thinner than the reach of the sample. A shell that stands
//!   on steel has that steel on one side of some facets, so not each facet
//!   of a sheet is empty.
//! - **A wall between two bodies is no sheet.** Two boxes that share a face
//!   also write it in the two windings. There is steel on its two sides, and
//!   the inside test is right.

use std::collections::{HashMap, HashSet};

use super::gjk::{add, cross, dot, scale, sub, V};
use super::{key, FixtureMesh};

/// How far from the facet its two sides are read, in pads of the mesh.
const PADS: f64 = 1e3;

/// Least reach of the sample of the shell law, in millimetres. It crosses
/// the 0.001 mm skin of #9146 and stays inside a closed solid of 0.02 mm.
const SKIN_MM: f64 = 2e-3;

/// The corners of `t` from the lowest one on, in its winding.
fn wound(t: &[V; 3]) -> [[u64; 3]; 3] {
    let [a, b, c] = t.map(key);
    if a <= b && a <= c {
        [a, b, c]
    } else if b <= c {
        [b, c, a]
    } else {
        [c, a, b]
    }
}

/// The normal of `t` with twice its area as its length, and that length.
/// `None` for a facet with no area.
fn normal(t: &[V; 3]) -> Option<(V, f64)> {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let l = dot(n, n).sqrt();
    (l.is_finite() && l > 1e-12).then_some((n, l))
}

/// The first facet of the shell of facet `i`; the path to it gets shorter.
fn root(up: &mut [usize], mut i: usize) -> usize {
    while let Some(&next) = up.get(i) {
        if next == i {
            break;
        }
        let over = up.get(next).copied().unwrap_or(next);
        if let Some(slot) = up.get_mut(i) {
            *slot = over;
        }
        i = next;
    }
    i
}

impl FixtureMesh {
    /// Does this mesh have a facet that is drawn in the two windings, or a
    /// whole shell, with nothing solid on either side? Then
    /// [`Self::contains`] cannot say what is inside that surface.
    #[must_use]
    pub fn has_sheet(&self) -> bool {
        self.has_empty_pair() || self.has_empty_shell()
    }

    /// Is there nothing solid `reach` off the centre of `t`, on either side?
    fn is_empty_at(&self, t: &[V; 3], (n, l): (V, f64), reach: f64) -> bool {
        let mid = scale(add(add(t[0], t[1]), t[2]), 1.0 / 3.0);
        let off = scale(n, reach / l);
        !super::ray::inside(self, add(mid, off)) && !super::ray::inside(self, sub(mid, off))
    }

    /// An empty facet that has the same corners a second time, in the other
    /// winding.
    fn has_empty_pair(&self) -> bool {
        let all: HashSet<_> = self.tris.iter().map(wound).collect();
        self.tris.iter().any(|t| {
            let [a, b, c] = wound(t);
            // One of the two copies is enough.
            if b > c || !all.contains(&[a, c, b]) {
                return false;
            }
            normal(t).is_some_and(|n| self.is_empty_at(t, n, PADS * self.pad))
        })
    }

    /// A shell (facets that hang together by their edges) that is empty at
    /// more than half of its area.
    fn has_empty_shell(&self) -> bool {
        let mut up: Vec<usize> = (0..self.tris.len()).collect();
        let mut first = HashMap::with_capacity(self.tris.len() * 2);
        for (i, t) in self.tris.iter().enumerate() {
            let [a, b, c] = t.map(key);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let j = *first.entry(if p < q { (p, q) } else { (q, p) }).or_insert(i);
                let (from, to) = (root(&mut up, i), root(&mut up, j));
                if let Some(slot) = up.get_mut(from) {
                    *slot = to;
                }
            }
        }
        let reach = (PADS * self.pad).max(SKIN_MM);
        // For each shell: the area that is empty, less the area that is not.
        let mut balance: HashMap<usize, f64> = HashMap::new();
        for (i, t) in self.tris.iter().enumerate() {
            let Some((n, l)) = normal(t) else { continue };
            let signed = if self.is_empty_at(t, (n, l), reach) { l } else { -l };
            *balance.entry(root(&mut up, i)).or_insert(0.0) += signed;
        }
        balance.values().any(|&b| b > 0.0)
    }
}
