//! #8281: the file form of a WCS row's stock anchor - the stock entity
//! and the box point its origin was placed on. Additive: a file without
//! the key opens with a fixed origin, and an older CamCraft that drops the
//! key keeps the stored origin where it is.
//!
//! Provenance: our own file grammar; no vendor material.

use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Serialize};

use super::{EntityDto, EntityKind, ProjectError};
use crate::schema::WcsStockAnchor;

/// The stock point of a WCS origin: `cell` holds 0 (min), 1 (centre) or
/// 2 (max) for X, Y and Z of the box of stock entity `stock`. `placed`
/// (absent unless a stock took the origin along) is where the user placed it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WcsStockAnchorDto {
    pub stock: String,
    pub cell: [u8; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed: Option<[f64; 3]>,
}

/// The row's anchor, written only on an anchored WCS.
pub(super) fn collect(world: &World, entity: &Entity, kind: Option<EntityKind>) -> Option<WcsStockAnchorDto> {
    if !matches!(kind, Some(EntityKind::Wcs)) {
        return None;
    }
    crate::wcs_stock_anchor::of_entity(world, entity).map(|a| WcsStockAnchorDto { stock: a.stock, cell: a.cell, placed: a.placed })
}

/// The fields that ride a WCS row only: a flip (#1720) and an anchor,
/// with indices 0 to 2 and a stock name.
pub(super) fn validate(dto: &EntityDto, kind: EntityKind) -> Result<(), ProjectError> {
    if dto.flip.is_some() && !matches!(kind, EntityKind::Wcs) {
        return Err(super::wire::corrupt(format!("'{}' records a flipped axis but is not a WCS", dto.name)));
    }
    let Some(a) = &dto.stock_anchor else { return Ok(()) };
    if !matches!(kind, EntityKind::Wcs) {
        return Err(super::wire::corrupt(format!("'{}' records a stock anchor but is not a WCS", dto.name)));
    }
    if a.stock.is_empty() || a.cell.iter().any(|i| *i > 2) {
        return Err(super::wire::corrupt(format!(
            "'{}' records a stock anchor with no stock name or an index above 2: {:?}",
            dto.name, a.cell
        )));
    }
    Ok(())
}

/// Land the row's anchor on its WCS entity.
pub(super) fn apply(world: &World, entity: &Entity, dto: Option<&WcsStockAnchorDto>) {
    if let Some(a) = dto {
        let anchor = WcsStockAnchor { stock: a.stock.clone(), cell: a.cell, placed: a.placed };
        crate::wcs_stock_anchor::set(world, entity, Some(&anchor));
    }
}
