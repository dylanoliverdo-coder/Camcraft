//! Indexed lookups over one face's edge uses for the kernel pcurves (#2802):
//! each lookup the trims make once per use is built once, and each loop over
//! the uses polls the kernel's cancel token.
//! Provenance: our own (counts and hash maps over the record's uses); no
//! HSMWorks material was consulted.

use std::collections::HashMap;
use std::hash::Hash;

use solidcore::{Kernel, SolidError};
use solidcore_ops::pcurve::{TrimFace, TrimUse};
use solidcore_record::brep::OrientedEdge;

use super::UseAt;

/// `Err` in the kernel's own cancel wording ("operation cancelled in
/// `operation`") when the read's stop token is cancelled.
pub(super) fn stopped(k: &Kernel, operation: &'static str) -> Result<(), String> {
    if k.is_cancelled() {
        Err(SolidError::Cancelled { operation }.to_string())
    } else {
        Ok(())
    }
}

/// The edges of the bare uses (`bare` sorted, as `sheet` makes it), each
/// once, in the order of its first bare use.
pub(super) fn bare_edges(
    k: &Kernel,
    face: &TrimFace<'_>,
    bare: &[UseAt],
) -> Result<Vec<usize>, String> {
    let mut seen = vec![false; face.edges.len()];
    let mut edges = Vec::new();
    for (li, l) in face.loops.iter().enumerate() {
        for (p, u) in l.iter().enumerate() {
            stopped(k, "solidcore_trims::bare_edges")?;
            let (Ok(li), Ok(p)) = (u32::try_from(li), u32::try_from(p)) else {
                return Err("too many uses".into());
            };
            if bare.binary_search(&(0, li, p)).is_err() {
                continue;
            }
            // `sheet` has refused every use whose edge is out of range.
            let e = u.edge as usize;
            let s = seen.get_mut(e).ok_or("edge reference")?;
            if !*s {
                *s = true;
                edges.push(e);
            }
        }
    }
    Ok(edges)
}

/// The first use, in loop order, of an edge the face uses once.
pub(super) fn used_once<'f>(k: &Kernel, face: &'f TrimFace<'_>) -> Result<&'f TrimUse, String> {
    let mut count = vec![0u32; face.edges.len()];
    for u in face.loops.iter().flatten() {
        stopped(k, "solidcore_trims::used_once")?;
        let c = count.get_mut(u.edge as usize).ok_or("edge reference")?;
        *c = c.saturating_add(1);
    }
    for u in face.loops.iter().flatten() {
        stopped(k, "solidcore_trims::used_once")?;
        if count.get(u.edge as usize) == Some(&1) {
            return Ok(u);
        }
    }
    Err("a face of seam edges only".into())
}

/// Each id's first position in `ids`.
pub(super) fn positions<T: Hash + Eq + Copy>(
    k: &Kernel,
    ids: &[T],
) -> Result<HashMap<T, usize>, String> {
    let mut at = HashMap::with_capacity(ids.len());
    for (i, &id) in ids.iter().enumerate() {
        stopped(k, "solidcore_trims::positions")?;
        at.entry(id).or_insert(i);
    }
    Ok(at)
}

/// The made face's uses by edge and way round, and by edge alone; each the
/// first such use in loop order.
pub(super) struct MadeUses<'m> {
    by_use: HashMap<(usize, bool), &'m OrientedEdge>,
    by_edge: HashMap<usize, &'m OrientedEdge>,
}

impl<'m> MadeUses<'m> {
    pub(super) fn new(k: &Kernel, made: &[&'m OrientedEdge]) -> Result<Self, String> {
        let mut by_use = HashMap::with_capacity(made.len());
        let mut by_edge = HashMap::with_capacity(made.len());
        for &m in made {
            stopped(k, "solidcore_trims::made_uses")?;
            by_use.entry((m.edge as usize, m.forward)).or_insert(m);
            by_edge.entry(m.edge as usize).or_insert(m);
        }
        Ok(Self { by_use, by_edge })
    }

    /// The first use of `edge` the way `forward` says.
    pub(super) fn get(&self, edge: usize, forward: bool) -> Option<&'m OrientedEdge> {
        self.by_use.get(&(edge, forward)).copied()
    }

    /// The first use of `edge` either way round.
    pub(super) fn any(&self, edge: usize) -> Option<&'m OrientedEdge> {
        self.by_edge.get(&edge).copied()
    }
}
