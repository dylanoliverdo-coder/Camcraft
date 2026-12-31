//! #1867: 2D Pocket, Adaptive2D and Offset2D on closed DXF sketch chains and layers.
//!
//! Provenance: original region building over `geometry::sketch_chains` and `geo2d::Region`
//! booleans. Chain nesting is measured by shared area, never by vertex tests.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;

use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::sketch_chains::ChainError;
use crate::machining2d::{GenError, Side};

use super::contour_sketch_pick::collect_chains;
use super::{FeatureSel, OpParams, SrcRef};

mod vcarve;

/// The chord tolerance for sketch arcs. It is the default of a new 2D Contour.
const SKETCH_AREA_TOL: f64 = 0.01;
/// Shared area at or below this is a touch, not an overlap.
const TOUCH_AREA_MM2: f64 = 1e-4;
/// Relative slack when a shared area equals the smaller chain's area.
const NEST_AREA_REL: f64 = 1e-6;
/// The refusal hint when the source names no closed chain or layer.
const PICK_HINT: &str = "pick closed chains or a layer of the DXF profile to pocket";

/// The region that the picked chains bound, with its counts.
pub(super) struct Resolved {
    pub(super) region: Region,
    closed: usize,
    islands: usize,
}

/// One closed chain as a region, with the number of chains of its profile that enclose it.
struct Piece {
    entity: String,
    label: String,
    region: Region,
    area: f64,
    bounds: (Point2, Point2),
    depth: usize,
}

/// True for the three kinds that cut a region of closed chains.
#[must_use]
pub(crate) fn is_area_kind(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. }
    )
}

/// True when `params` is an area kind and `src` names at least one DXF sketch profile.
#[must_use]
/// A V-Carve on a whole profile (#7134) reads its region here too.
pub(crate) fn is_sketch_area(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    (is_area_kind(params) && !crate::sketch_model::source_profiles(world, src).is_empty())
        || vcarve::applies(world, src, params)
}

/// True when an area kind picks a layer on which the chainer rejected geometry (#5609). A path
/// cached before the refusal may have been made without a loop of the drawing, so its stamp moves.
#[must_use]
pub(crate) fn lost_picked_geometry(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    is_area_kind(params) && refuse_lost_geometry(world, src).is_err()
}

/// The region that the picked closed chains and layers bound.
pub(crate) fn resolve_region(world: &World, src: &SrcRef, params: &OpParams) -> Result<Region, GenError> {
    if vcarve::applies(world, src, params) {
        return vcarve::resolve_region(world, src, params);
    }
    resolve(world, src, params).map(|r| r.region)
}

/// Summary note and early refusal for the selection account, as `contour_sketch::account` gives them.
pub(crate) fn account(
    world: &World,
    src: &SrcRef,
    params: &OpParams,
) -> (Vec<String>, Option<String>, Option<bool>) {
    match resolve(world, src, params) {
        Ok(r) => {
            let closed = r.closed;
            let islands = r.islands;
            (
                vec![format!("DXF sketch area: {closed} closed chains, {islands} as islands")],
                None,
                None,
            )
        }
        Err(e) => (Vec::new(), Some(e.to_string()), None),
    }
}

fn resolve(world: &World, src: &SrcRef, params: &OpParams) -> Result<Resolved, GenError> {
    if !matches!(src, SrcRef::Selection(_)) {
        return Err(GenError::Invalid(PICK_HINT.to_string()));
    }
    let (climb, tilted) = match params {
        OpParams::Pocket { climb, tilt, .. }
        | OpParams::Adaptive2D { climb, tilt, .. }
        | OpParams::Offset2D { climb, tilt, .. } => (*climb, tilt.is_some()),
        _ => return Err(GenError::Invalid("not a 2D Pocket, Adaptive or Offset operation".into())),
    };
    if tilted {
        return Err(GenError::Invalid(
            "a pocket on DXF sketch chains takes no tilt. Clear the tilt.".into(),
        ));
    }
    refuse_lost_geometry(world, src)?;
    closed_region(world, src, climb, "pocket", PICK_HINT)
}

/// The region that the closed chains of `src` bound, nested by shared area (even depth is
/// material to cut, odd depth an island). `verb` names the cut in the refusals; `hint` is the
/// refusal when `src` names no chain. An open chain, a chain with no area and two chains that
/// overlap in part are refused by name (#1867; V-Carve on a whole profile, #7134).
pub(super) fn closed_region(
    world: &World,
    src: &SrcRef,
    climb: bool,
    verb: &str,
    hint: &str,
) -> Result<Resolved, GenError> {
    // A pocket has no side, so the side and the overrides are neutral here.
    let items = match collect_chains(world, src, SKETCH_AREA_TOL, Side::Inside, climb, &[]) {
        Ok(items) => items,
        Err(GenError::Empty(_)) => return Err(GenError::Invalid(hint.to_string())),
        Err(e) => return Err(e),
    };
    if let Some(open) = items.iter().find(|i| !i.closed) {
        return Err(GenError::Invalid(format!(
            "{} is an open chain, and a {verb} needs closed chains",
            open.label
        )));
    }
    if items.is_empty() {
        return Err(GenError::Invalid(hint.to_string()));
    }

    let mut pieces = Vec::with_capacity(items.len());
    for item in &items {
        let region = Region::new(vec![Loop::new(item.pts.clone())?])?;
        let area = region.area();
        if area <= TOUCH_AREA_MM2 {
            return Err(GenError::Invalid(format!("{} encloses no area", item.label)));
        }
        let Some(bounds) = region.bounds() else {
            return Err(GenError::Invalid(format!("{} encloses no area", item.label)));
        };
        pieces.push(Piece {
            entity: item.entity.clone(),
            label: item.label.clone(),
            region,
            area,
            bounds,
            depth: 0,
        });
    }

    for i in 0..pieces.len() {
        for j in (i + 1)..pieces.len() {
            if !boxes_touch(pieces[i].bounds, pieces[j].bounds) {
                continue;
            }
            let shared = pieces[i].region.intersect(&pieces[j].region)?.area();
            if shared <= TOUCH_AREA_MM2 {
                continue;
            }
            let (small, big) = if pieces[i].area <= pieces[j].area { (i, j) } else { (j, i) };
            let small_area = pieces[small].area;
            let big_area = pieces[big].area;
            let slack = TOUCH_AREA_MM2 + NEST_AREA_REL * small_area;
            let nested = (shared - small_area).abs() <= slack && big_area > small_area + slack;
            if !nested {
                return Err(GenError::Invalid(format!(
                    "chains {} and {} overlap in part. Pick chains that are separate, nested or only touching.",
                    pieces[i].label, pieces[j].label
                )));
            }
            if pieces[small].entity == pieces[big].entity {
                pieces[small].depth += 1;
            }
        }
    }

    let mut by_profile: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (k, piece) in pieces.iter().enumerate() {
        by_profile.entry(piece.entity.clone()).or_default().push(k);
    }
    let mut total = Region::default();
    for members in by_profile.values() {
        let max_depth = members.iter().map(|&k| pieces[k].depth).max().unwrap_or(0);
        let mut region = Region::default();
        for d in 0..=max_depth {
            let mut layer = Region::default();
            for &k in members.iter().filter(|&&k| pieces[k].depth == d) {
                layer = layer.union(&pieces[k].region)?;
            }
            region = if d % 2 == 0 {
                region.union(&layer)?
            } else {
                region.difference(&layer)?
            };
        }
        total = total.union(&region)?;
    }
    if total.area() <= TOUCH_AREA_MM2 {
        return Err(GenError::Invalid(format!("the picked chains leave no area to {verb}")));
    }
    let islands = pieces.iter().filter(|p| p.depth % 2 == 1).count();
    Ok(Resolved {
        region: total,
        closed: pieces.len(),
        islands,
    })
}

/// A picked layer never loses a loop without a word (#5609). The chainer lists what it could
/// not chain and repairs nothing; a pocket on the chains that are left would clear a loop that
/// the drawing has. A repeat of kept geometry loses nothing, so it is let through.
fn refuse_lost_geometry(world: &World, src: &SrcRef) -> Result<(), GenError> {
    let SrcRef::Selection(items) = src else {
        return Ok(());
    };
    for item in items {
        let FeatureSel::SketchLayer(layer) = &item.feature else {
            continue;
        };
        let Some((_, sketch)) = crate::sketch::find(world, &item.entity) else {
            continue;
        };
        let lost = sketch.data.chains().rejected.iter().find(|rejected| {
            &rejected.layer == layer
                && !matches!(
                    rejected.error,
                    ChainError::DuplicatePrimitive { .. } | ChainError::DuplicateChain { .. }
                )
        });
        if let Some(rejected) = lost {
            return Err(GenError::Invalid(format!(
                "DXF profile '{}' has unusable geometry on layer '{layer}': {}. Fix the drawing, or pick its closed chains.",
                item.entity, rejected.error
            )));
        }
    }
    Ok(())
}

/// True when two XY boxes, each as (min, max), overlap or touch.
fn boxes_touch(a: (Point2, Point2), b: (Point2, Point2)) -> bool {
    a.0.x <= b.1.x && b.0.x <= a.1.x && a.0.y <= b.1.y && b.0.y <= a.1.y
}
