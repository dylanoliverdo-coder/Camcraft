//! #5605: the closed chains and layers of a placed DXF profile as an
//! operation's include / exclude area boundary - the command door that
//! names an open chain, the region the generator clips with (the region
//! a 2D Pocket on the same chains cuts), and the stamp input that follows
//! the profile's placement and drawing.
//!
//! Provenance: our own glue over this repo's `area_sketch` region build
//! and sketch stamp digest; no vendor material consulted.

use std::hash::{DefaultHasher, Hasher};

use flecs_ecs::prelude::{Entity, World};

use crate::geo2d::{Loop, Region};
use crate::machining2d::{GenError, Side};

use super::{FeatureSel, GeoSel, OpParams, OpType, SrcRef};

/// The chord tolerance a boundary chain is read at (a new 2D Contour's default).
const CHAIN_TOL: f64 = 0.01;
/// A loop at or below this area (mm²) encloses nothing.
const NO_AREA_MM2: f64 = 1e-4;

fn names_a_profile(world: &World, picks: &[GeoSel]) -> bool {
    picks.iter().any(|g| crate::sketch::find(world, &g.entity).is_some())
}

/// The frame refusals: the region is read from the profile's placed
/// world pose, which is the cut frame only for an untilted operation in a
/// setup that holds its part as modelled.
fn frame_problem(world: &World, setup: Option<&str>, params: &OpParams) -> Option<String> {
    if params.tilt().is_some() {
        return Some("a 3+2 tilted operation takes no DXF sketch boundary - reset its orientation to World".into());
    }
    let turned = crate::setup_align::alignment(world, setup).is_some();
    turned.then(|| {
        "the setup turns its part (a part alignment), and a DXF sketch boundary is read only in a setup that holds the part as modelled - clear the turn or pick model boundaries".into()
    })
}

/// The command door for the area picks. Picks that name no DXF profile
/// keep the profile law's verdict unchanged; picks on a profile must be
/// its sketch chains or layers, in the operation's own setup, untilted,
/// each chain closed around an area.
pub(crate) fn gate(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> Result<(), String> {
    let items = match src {
        SrcRef::Selection(items) if names_a_profile(world, items) => items,
        _ => return crate::sketch_model::source_problem(world, setup, src, params).map_or(Ok(()), Err),
    };
    for g in items {
        let Some((_, sketch)) = crate::sketch::find(world, &g.entity) else {
            return Err(format!(
                "'{}' is a model and the other boundary picks are on a DXF profile - pick boundaries from one or the other",
                g.entity
            ));
        };
        if !matches!(g.feature, FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_)) {
            return Err(format!("'{}' is a DXF profile - pick a closed sketch chain or layer as the boundary", g.entity));
        }
        let home = crate::setup::effective(world, sketch.setup.as_deref());
        if home != crate::setup::effective(world, setup) {
            return Err(format!(
                "'{}' is a DXF profile on the stock of {} - an operation's boundary takes the profiles of its own setup only",
                g.entity,
                home.map_or_else(|| "another setup".to_owned(), |s| format!("setup '{s}'"))
            ));
        }
    }
    if let Some(why) = frame_problem(world, setup, params) {
        return Err(why);
    }
    let chains = super::contour_sketch_pick::collect_chains(world, src, CHAIN_TOL, Side::Inside, true, &[])
        .map_err(|e| e.to_string())?;
    for c in &chains {
        if !c.closed {
            return Err(format!(
                "{} is an open chain - an include / exclude boundary must enclose an area; pick closed chains",
                c.label
            ));
        }
        let encloses = Loop::new(c.pts.clone()).and_then(|l| Region::new(vec![l])).is_ok_and(|r| r.area() > NO_AREA_MM2);
        if !encloses {
            return Err(format!("{} encloses no area - an include / exclude boundary must enclose one", c.label));
        }
    }
    Ok(())
}

/// The region a boundary's picks on a DXF profile bound (nested chains
/// make islands), or `None` when no pick is on a profile.
pub(super) fn ring(
    world: &World,
    setup: Option<&str>,
    picks: &[GeoSel],
    params: &OpParams,
) -> Option<Result<Region, GenError>> {
    if !names_a_profile(world, picks) {
        return None;
    }
    // A tilted frame or a turned setup is refused here, so the caller's
    // tilted frame never applies to a sketch boundary.
    if let Some(why) = frame_problem(world, setup, params) {
        return Some(Err(GenError::Invalid(why)));
    }
    // The pocket's own reading of closed chains: raw placed loops, no offset.
    let probe = super::retype_params(params, OpType::Pocket as usize);
    Some(
        super::area_sketch::resolve_region(world, &SrcRef::Selection(picks.to_vec()), &probe)
            .map_err(|e| GenError::Invalid(format!("the DXF sketch boundary: {e}"))),
    )
}

/// A boundary pick's stamp input when its entity is a DXF profile: the
/// profile's placed pose and its drawing. `Some(false)` (nothing written)
/// for any other entity; `None` for a profile with no pose.
pub(super) fn stamp_pick(world: &World, entity: &Entity, h: &mut DefaultHasher) -> Option<bool> {
    let Some(sketch) = crate::sketch::sketch_of(world, entity) else {
        return Some(false);
    };
    let pose = crate::sketch::world_pose(world, entity)?;
    h.write(b"sketch-boundary");
    for v in [pose.pos.x, pose.pos.y, pose.pos.z, pose.rot[0], pose.rot[1], pose.rot[2], pose.rot[3]] {
        h.write(&v.to_bits().to_le_bytes());
    }
    super::stamp::write_sketch_digest(&sketch, h);
    Some(true)
}
