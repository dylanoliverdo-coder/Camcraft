//! Per-chain override lifetime at edit and generation doors (#4717).
//! Provenance: existing DXF chain selection traversal and undoable operation commands.

use flecs_ecs::prelude::World;

use super::{ChainOverride, ChainSide, FeatureSel, GeoSel, OpParams, SrcRef};
use crate::geometry::sketch_chains::ChainId;
use crate::machining2d::GenError;

fn sided(row: &ChainOverride) -> bool {
    matches!(row.side, Some(ChainSide::Left | ChainSide::Right))
}

fn selected(world: &World, src: &SrcRef) -> Result<Vec<(String, ChainId)>, GenError> {
    let mut keys = Vec::new();
    super::contour_sketch_pick::visit_src_chains(world, src, |entity, _, chain, _| {
        keys.push((entity.to_owned(), chain.id()));
        Ok(())
    })?;
    Ok(keys)
}

fn has_profile(world: &World, src: &SrcRef) -> bool {
    !crate::sketch_model::source_profiles(world, src).is_empty()
}

fn refusal(world: &World, rows: &[ChainOverride], picked: &[(String, ChainId)], explicit: bool, allow_open_sides: bool) -> Option<String> {
    for row in rows {
        let pick = GeoSel { entity: row.entity.clone(), feature: FeatureSel::SketchChain(row.chain) };
        let label = crate::pick::geo_label(world, &pick);
        if !picked.contains(&(row.entity.clone(), row.chain)) {
            if explicit || sided(row) {
                return Some(format!("{label} (entity '{}', stored chain {}): per-chain override is not in this operation's selected chains; re-pick the chain", row.entity, row.chain));
            }
            // Old files may retain Inside, Outside or Reverse-only rows after
            // a re-pick. They were dormant before open-side support and stay so.
            continue;
        }
        let Some((_, sketch)) = crate::sketch::find(world, &row.entity) else {
            return Some(format!("{label}: the per-chain override needs a DXF profile; re-pick it"));
        };
        let Some(chain) = sketch.data.chains().find(row.chain) else {
            return Some(format!("{label}: the per-chain override no longer names a chain; re-pick it"));
        };
        if let Some(side) = row.side {
            if !allow_open_sides && matches!(side, ChainSide::Left | ChainSide::Right) {
                return Some(format!(
                    "{label}: {} side compensation is not allowed on Plasma Profile - choose Inside, Outside, or Auto (open chains cut on centerline only)",
                    side.word()
                ));
            }
            let valid = match side {
                ChainSide::Inside | ChainSide::Outside => chain.is_closed(),
                ChainSide::Left | ChainSide::Right => !chain.is_closed(),
            };
            if !valid {
                return Some(format!("{label} is {} sketch chain - {} side needs {} sketch chain",
                    if chain.is_closed() { "a closed" } else { "an open" }, side.word(),
                    if side.is_material_side() { "a closed" } else { "an open" }));
            }
        }
    }
    None
}

fn checked_rows(world: &World, src: &SrcRef, rows: &[ChainOverride], explicit: bool, allow_open_sides: bool) -> Result<Option<String>, GenError> {
    if rows.is_empty() { return Ok(None) }
    match selected(world, src) {
        Ok(picked) => Ok(refusal(world, rows, &picked, explicit, allow_open_sides)),
        // A failed walk is not a complete list of what the source picks. Keep
        // its own error for sided instructions; legacy rows defer to base flow.
        Err(error) if has_profile(world, src) => {
            if explicit || rows.iter().any(sided) { Err(error) } else { Ok(None) }
        }
        Err(_) => Ok(refusal(world, rows, &[], explicit, allow_open_sides)),
    }
}

fn message(error: GenError) -> String {
    match error { GenError::Invalid(text) => text, other => other.to_string() }
}

pub(super) fn generation_refusal(world: &World, src: &SrcRef, params: &OpParams) -> Option<String> {
    let rows = params.chain_overrides();
    if rows.is_empty() { return None }
    let allow_open = matches!(params, OpParams::Contour { .. });
    checked_rows(world, src, rows, false, allow_open).unwrap_or_else(|error| Some(message(error)))
}

/// The common generation door retains the reader's exact error and kind.
pub(super) fn generation_check(world: &World, src: &SrcRef, params: &OpParams) -> Result<(), GenError> {
    let rows = params.chain_overrides();
    let allow_open = matches!(params, OpParams::Contour { .. });
    if !rows.is_empty() && let Some(why) = checked_rows(world, src, rows, false, allow_open)? {
        return Err(GenError::Invalid(why));
    }
    Ok(())
}

/// Reconcile inherited rows in the same operation swap as the new picks/source.
pub(crate) fn reconcile_chain_rows(world: &World, src: &SrcRef, params: &mut OpParams) {
    let Some(chain_overrides) = params.chain_overrides_mut() else { return };
    let picked = match selected(world, src) {
        Ok(keys) => keys,
        Err(_) if has_profile(world, src) => return,
        Err(_) => Vec::new(),
    };
    chain_overrides.retain(|row| !sided(row) || picked.contains(&(row.entity.clone(), row.chain)));
}

/// Rows explicitly submitted with MCP picks must all name a selected chain.
pub(crate) fn side_pick_sane(world: &World, params: &OpParams, src: &SrcRef) -> Option<String> {
    let rows = params.chain_overrides();
    let allow_open = matches!(params, OpParams::Contour { .. });
    if !rows.is_empty()
        && let Some(why) = checked_rows(world, src, rows, true, allow_open).unwrap_or_else(|error| Some(message(error)))
    { return Some(why) }
    super::contour_sketch_open::whole_source_refusal(world, src, params)
}

/// An unrelated parameter edit cannot be held by an unchanged override row.
pub(crate) fn side_edit_sane(world: &World, params: &OpParams, prev: &OpParams, src: &SrcRef) -> Option<String> {
    let rows = params.chain_overrides();
    if !rows.is_empty() {
        let old = prev.chain_overrides();
        let allow_open = matches!(params, OpParams::Contour { .. });
        let changed: Vec<_> = rows.iter().filter(|row| !old.contains(row)).cloned().collect();
        if let Some(why) = checked_rows(world, src, &changed, true, allow_open).unwrap_or_else(|error| Some(message(error))) { return Some(why) }
    }
    super::contour_sketch_open::whole_source_refusal(world, src, params)
}
