//! The Waterjet Profile's cut data from the nozzle's recipe (#3047): with
//! `use_recipe` on, the row of the nozzle's cutting data for the stock
//! material in force and the sheet's thickness (top minus bottom) gives
//! the kerf, the cut feed, the pierce time and the abrasive delay - read
//! once at the job's collect, so the world-free generation sees plain
//! numbers. No row for that pair is refused by name; the nearest
//! thickness never stands in.
//!
//! Provenance: our own glue over our recipe table (#1881,
//! `cutting_rows::waterjet_row_for`); general abrasive-waterjet practice.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::machining2d::GenError;
use crate::schema::Operation;
use crate::tools::{Tool, ToolKind, WorkMaterial};

use super::types::{OpParams, WaterjetOp};
use super::ResolvedHeights;

/// The op's parameters as the generation reads them: the stored ones,
/// except a Waterjet Profile on a nozzle with the recipe option on, whose
/// cut data comes from the recipe. Any other tool kind passes through to
/// the waterjet generator's own refusal of it.
pub(super) fn resolved(world: &World, op: &Operation, tool: &Tool, hs: &ResolvedHeights) -> Result<OpParams, GenError> {
    match &op.params {
        OpParams::WaterjetProfile(p) if p.use_recipe && tool.kind == ToolKind::Waterjet => {
            let material = crate::stock_material::in_force(world, op.setup.as_deref());
            apply(p, &op.tool, tool, material, hs).map(OpParams::WaterjetProfile)
        }
        _ => Ok(op.params.clone()),
    }
}

/// The cut data a Waterjet Profile cuts at, for a reader that shows it
/// (#6520): with the recipe option on and a nozzle, the recipe's numbers
/// through the same lookup as [`resolved`], or its refusal word for word;
/// `None` when the stated numbers are the ones that cut. The sheet's
/// heights resolve as generation resolves an untilted op.
#[must_use]
pub fn in_use(world: &World, setup: Option<&str>, src: &super::SrcRef, params: &OpParams, tool_name: &str, tool: &Tool) -> Option<Result<WaterjetOp, String>> {
    let OpParams::WaterjetProfile(p) = params else { return None };
    if !(p.use_recipe && tool.kind == ToolKind::Waterjet) {
        return None;
    }
    let read = super::resolve_params(world, setup, Some(src), params).and_then(|hs| {
        apply(p, tool_name, tool, crate::stock_material::in_force(world, setup), &hs).map_err(|e| match e {
            GenError::Invalid(why) => why,
            other => other.to_string(),
        })
    });
    Some(read)
}

/// [`resolved`]'s world-free half: `op` with the recipe's numbers.
pub(super) fn apply(op: &WaterjetOp, tool_name: &str, tool: &Tool, material: Option<WorkMaterial>, hs: &ResolvedHeights) -> Result<WaterjetOp, GenError> {
    let Some(material) = material else {
        return Err(GenError::Invalid(
            "waterjet profile: 'use the nozzle's recipe' needs a workpiece material - state one on the setup's stock or the document"
                .into(),
        ));
    };
    let (Some(top), Some(bottom)) = (hs.top, hs.bottom) else {
        return Err(GenError::Invalid("waterjet profile: the sheet's top and bottom must both resolve".into()));
    };
    // Snapped to a millionth of a millimetre only to drop the residue of
    // the subtraction; the recipe lookup itself is exact.
    let thickness = ((top - bottom) * 1e6).round() / 1e6;
    if !thickness.is_finite() || thickness <= 0.0 {
        return Err(GenError::Invalid(format!(
            "waterjet profile: the sheet's bottom ({bottom:.3}) must stand below its top ({top:.3}) to read a recipe"
        )));
    }
    let row = camcraft_tools::cutting_rows::waterjet_row_for(&tool.cutting, material, thickness);
    let Some((feed, Some(w))) = row.map(|r| (r.feed, r.waterjet)) else {
        return Err(GenError::Invalid(format!(
            "waterjet profile: the nozzle '{tool_name}' has no recipe for {} at {thickness:.3} mm - add one to its cutting data, or turn 'use the nozzle's recipe' off",
            material.label()
        )));
    };
    Ok(WaterjetOp { kerf: Some(w.kerf), feed, pierce_time: w.pierce_time, abrasive_delay: w.abrasive_delay, ..op.clone() })
}

/// The recipe rows' share of the stamp: written only for a Waterjet
/// Profile with the option on, so no other stamp moves. A re-stated
/// recipe is a different cut, marked Stale through here.
pub(super) fn stamp_rows(tool: &Tool, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !matches!(params, OpParams::WaterjetProfile(p) if p.use_recipe) {
        return;
    }
    h.write(b"waterjet-recipe-3047");
    for r in tool.cutting.iter() {
        let Some(w) = r.waterjet else { continue };
        h.write(r.material.map_or("", WorkMaterial::word).as_bytes());
        for v in [r.feed, w.thickness, w.kerf, w.pierce_time, w.abrasive_delay] {
            h.write(&v.to_bits().to_le_bytes());
        }
    }
}

/// The material's share of the stamp, beside [`stamp_rows`]: the
/// material in force picks the row.
pub(super) fn stamp_material(world: &World, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::WaterjetProfile(p) if p.use_recipe) {
        h.write(b"waterjet-recipe-material");
        h.write(crate::stock_material::in_force(world, setup).map_or("", WorkMaterial::word).as_bytes());
    }
}
