//! #6858: the region the generator reads from a selection's closed
//! loops (`Region::new`, nesting parity, overlapping rings fused), for the
//! viewport's side arrows: the viz asks this region where the tool side
//! lies, so it can never disagree with generation about holes. Provenance:
//! our own display law over `selection_geometry`; no vendor material.

use super::*;

/// The closed-loop region of `items` as `selection_geometry` and the
/// generators build it, or `None` when the selection has no closed loop or
/// refuses (the arrows then draw nothing).
#[must_use]
pub fn region(world: &World, setup: Option<&str>, items: &[GeoSel], params: &OpParams) -> Option<Region> {
    // A drawn (sketch) Chamfer reads its closed chains one by one, as the
    // sketch plan does; model picks go through the selection walk.
    let src = SrcRef::Selection(items.to_vec());
    let loops: Vec<Loop> = if super::chamfer_sketch::is_sketch_chamfer(world, &src, params) {
        let OpParams::Chamfer2D { tolerance, side, climb, .. } = params else {
            return None;
        };
        super::contour_sketch_pick::collect_chains(world, &src, *tolerance, *side, *climb, &[])
            .ok()?
            .into_iter()
            .filter(|c| c.closed)
            .filter_map(|c| Loop::new(c.pts.clone()).ok())
            .collect()
    } else {
        selection::selection_geometry(world, setup, items, params).ok()?.0
    };
    if loops.is_empty() {
        return None;
    }
    Region::new(loops).ok()
}
