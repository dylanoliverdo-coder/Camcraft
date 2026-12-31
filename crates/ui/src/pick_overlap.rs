//! A face pick and a tangent-band pick of one entity never overlap in the
//! geometry list (#5890): adding the band takes out the faces it holds,
//! and a face the list's band already holds is refused by name.
//! Provenance: our own list rule over `geometry::feature` patches; no
//! outside source.

use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use flecs_ecs::prelude::World;

/// The faces a stored `Patch` covers on `entity`; empty when it is gone.
fn covered(world: &World, entity: &str, id: u64) -> Vec<u64> {
    let Some(e) = model::find_by_name(world, entity) else { return Vec::new() };
    let Some(features) = model::features_of(world, &e) else { return Vec::new() };
    model::patches(&features).iter().find(|p| p.id == id).map(|p| p.faces.clone()).unwrap_or_default()
}

/// The faces a pick stands for: a face itself, a patch's members.
fn faces_of(world: &World, g: &GeoSel) -> Vec<u64> {
    match &g.feature {
        FeatureSel::Face(f) => vec![*f],
        FeatureSel::Patch(id) => covered(world, &g.entity, *id),
        _ => Vec::new(),
    }
}

/// `base` plus `pick`, with no face twice: listed faces and patches that
/// lie inside the new pick leave the list; a pick that lies inside a
/// listed patch adds nothing. `Err` names why.
pub(crate) fn fold(world: &World, base: Vec<GeoSel>, pick: &GeoSel) -> Result<Vec<GeoSel>, &'static str> {
    let new = faces_of(world, pick);
    if new.is_empty() {
        let mut items = base;
        items.push(pick.clone());
        return Ok(items);
    }
    let mut items = Vec::with_capacity(base.len() + 1);
    for g in base {
        let held = if g.entity == pick.entity { faces_of(world, &g) } else { Vec::new() };
        if held.is_empty() {
            items.push(g);
        } else if new.iter().all(|f| held.contains(f)) {
            return Err("is already part of the picked tangent faces");
        } else if !held.iter().all(|f| new.contains(f)) {
            items.push(g); // overlaps in part only: both stay, as picked
        }
    }
    items.push(pick.clone());
    Ok(items)
}
