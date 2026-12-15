//! Pocket-family ladder plane builder for selection regions (split from `operation/area.rs`).

use super::*;

/// The part's facets and the ladder planes, top down.
type PocketLadder = (Vec<Triangle>, Vec<f64>);

/// The part facets and ladder planes the pocket region law reads, or
/// `None` where it does not apply: not a pocket-family kind, or picks
/// that touch the setup's stock (stock is the material to remove, not a
/// part to keep - the depth verify's `part_solid` rule).
pub(in crate::operation) fn pocket_ladder(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &OpParams,
) -> Result<Option<PocketLadder>, GenError> {
    let (top, bottom, stepdown) = match params {
        OpParams::Pocket { top_z, bottom_z, stepdown, .. }
        | OpParams::Adaptive2D { top_z, bottom_z, stepdown, .. }
        | OpParams::Offset2D { top_z, bottom_z, stepdown, .. } => (*top_z, *bottom_z, *stepdown),
        _ => return Ok(None),
    };
    let stock_name = crate::setup::stock_entity_name(world, setup);
    if items.is_empty() || items.iter().any(|g| g.entity == stock_name) {
        return Ok(None);
    }
    let sel = SrcRef::Selection(items.to_vec());
    let material = material_of(world, setup, &sel)?;
    if material.facets.is_empty() {
        return Ok(None);
    }
    // Unresolvable heights are the generator's refusal of record (named
    // there, in its precedence); the region law simply stands down.
    let (Some(t), Some(b)) =
        (resolve_height(world, setup, Some(&sel), top), resolve_height(world, setup, Some(&sel), bottom))
    else {
        return Ok(None);
    };
    let Some(b) = super::super::floor_stock::shift_bottom(params, b) else {
        return Ok(None);
    };
    let mt = stock_top(world, setup, &material.facets, material.top, None);
    Ok(Some((material.facets, ladder_planes(t, mt, b, params.ladder_stepdown(t, b, stepdown)))))
}
