//! #4081, #9574: the contours of a Laser Profile on a placed DXF profile - the
//! whole profile, its picked layers or its picked chains - through the
//! placement, as world XY rings and open runs. The kerf side of each ring comes
//! from the nesting of the rings in the generator (no solid model).
//!
//! The generator sees only the rings that are cut. So a picked ring is refused
//! when the drawing reads it as a different side than the picks do: a hole
//! without the outline round it would be cut as a part. A laser has no side for
//! each chain, so the text says what to pick or to repair.
//!
//! Provenance: original CamCraft code over our own sketch chains and
//! placement; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::ContourRole;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::sketch_chains::{outline_faults, ChainClearance, LoopRole, OutlineFault, SketchChainRef};
use crate::machining2d::{AutoSide, GenError};
use crate::sheet::{nest, Voice};

use super::contour_sketch_pick::{transform_chain_pts, visit_src_chains};
use super::dxf_outline::{refuse_broken_outline, AutoSides, Cut};
use super::dxf_way_out::FRAME;
use super::selection::SelectionGeometry;
use super::{dxf_hatch, dxf_way_out, FeatureSel, OpParams, SrcRef};

/// The chord tolerance that a chain's arcs are sampled at, in mm.
const CHORD: f64 = 0.005;

/// True when `params` is a Laser Profile and `src` names at least one DXF profile.
#[must_use]
pub(super) fn is_sketch_laser(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    matches!(params, OpParams::LaserProfile(_)) && !crate::sketch_model::source_profiles(world, src).is_empty()
}

/// Every chain that `src` takes of its DXF profiles, placed: closed rings, and
/// open runs. Ask [`is_sketch_laser`] first: when `src` names no DXF profile, a
/// solid's silhouette or its picks are cut instead.
pub(super) fn resolve(world: &World, src: &SrcRef) -> Result<SelectionGeometry, GenError> {
    refuse_broken_outline(world, src, Cut::Laser)?;
    let picked = matches!(src, SrcRef::Selection(_));
    let mut loops: Vec<Loop> = Vec::new();
    // The label of each picked ring, and its role in the whole drawing.
    let mut roles: Vec<(String, LoopRole)> = Vec::new();
    let mut runs: Vec<Vec<Point2>> = Vec::new();
    let mut sides = AutoSides::default();
    visit_src_chains(world, src, |name, pose, chain, label| {
        let Some(pose) = pose else {
            return Err(GenError::Invalid(format!("DXF profile '{name}' has no stock to lie on - set up stock first")));
        };
        let mut pts = transform_chain_pts(pose, &chain.sample(CHORD))?;
        if !chain.is_closed() {
            runs.push(pts);
            return Ok(());
        }
        // #10168: a hole in an outline that is a HATCH only. The whole profile has the same fault.
        if chain.nesting().is_some_and(Result::is_ok) && let Some(why) = dxf_hatch::unsure_in(world, name, chain.id()) {
            return Err(GenError::Invalid(format!(
                "laser profile: {label}: cannot determine inside vs outside automatically, because {why} {}",
                dxf_way_out::HATCH_LASER
            )));
        }
        if picked && let Some(nesting) = chain.nesting() {
            let unsure = sides.unsure(world, name).filter(|_| !holds_the_picked_runs(world, src, name, chain));
            let role = match (nesting, unsure) {
                (Ok(n), None) => Ok(n.role),
                (Ok(_), Some(why)) => Err(format!(
                    "because {why} Close the gap in the drawing. A laser profile has no side for one chain: if the open contours \
                     are lines to cut or to mark, cut this ring from a drawing without them. {FRAME}"
                )),
                (Err(e), _) => Err(format!("because {e}. Repair the outline in the drawing: a laser profile has no side for one chain. {FRAME}")),
            };
            let role = role
                .map_err(|why| GenError::Invalid(format!("laser profile: {label}: cannot determine inside vs outside automatically, {why}")))?;
            roles.push((label.clone(), role));
        }
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        let ring = Loop::new(pts)
            .map_err(|e| GenError::Invalid(format!("laser profile: {label} of DXF profile '{name}' is not a cuttable ring: {e}")))?;
        loops.push(ring);
        Ok(())
    })?;
    if picked {
        if loops.is_empty() && runs.is_empty() {
            return Err(GenError::Empty("the DXF profile selection contains no cuttable closed or open chains".into()));
        }
        same_sides(&loops, &roles)?;
    }
    Ok((loops, runs, AutoSide::Undecided("a laser profile reads the side from the nesting of its rings".into())))
}

/// How a laser gets its answer for a drawing with open contours (#9675): each one is
/// picked by itself, so it is stated as a run, and `ring` holds them all. An
/// outline round the ring has no piece in it, so the ring keeps its side. Each
/// other ring of the drawing stays unsure.
pub(super) fn holds_the_picked_runs(world: &World, src: &SrcRef, name: &str, ring: SketchChainRef<'_>) -> bool {
    let (SrcRef::Selection(items), Some((_, sketch)), SketchChainRef::Closed(ring)) = (src, crate::sketch::find(world, name), ring) else {
        return false;
    };
    let (data, Ok(mut room)) = (&sketch.data, ChainClearance::new(ring)) else { return false };
    let picked = |id| items.iter().any(|g| g.entity == name && matches!(&g.feature, FeatureSel::SketchChain(c) if *c == id));
    let mut holds = |curve| room.contains_curve(0, curve, data.join_tolerance()).unwrap_or(false);
    data.chains().open.iter().all(|run| run.segments.iter().all(|s| holds(&s.curve)) && picked(run.id))
        && outline_faults(data.primitives(), data.chains(), data.join_tolerance())
            .is_ok_and(|faults| faults.iter().all(|f| matches!(f, OutlineFault::Open { left_out: None, .. })))
}

/// Refuse a ring that the generator would cut on a different side than the
/// whole drawing says. It asks the generator's own reading of the rings.
fn same_sides(loops: &[Loop], roles: &[(String, LoopRole)]) -> Result<(), GenError> {
    let read = nest::contours(loops, &[], &Region::empty(), Voice::LASER)?;
    for (ring, (label, role)) in read.iter().zip(roles) {
        let why = match (role, ring.role) {
            (LoopRole::Outer, ContourRole::Inner) => "an outline in the drawing, but the picks make it a hole",
            (LoopRole::Hole, ContourRole::Outer) => "a hole in the drawing, but the picks make it an outline",
            _ => continue,
        };
        return Err(GenError::Invalid(format!(
            "laser profile: {label} is {why}, so the kerf would stand on the wrong side of it. Pick also each closed outline of the \
             part that stands round it. {FRAME}"
        )));
    }
    Ok(())
}

/// The region that the rings of `src` bound, for the preview; `None` when it has none.
pub(super) fn region(world: &World, src: &SrcRef) -> Option<Region> {
    let (loops, ..) = resolve(world, src).ok()?;
    if loops.is_empty() {
        return None;
    }
    Region::new(loops).ok()
}

/// The notes and the early refusal for the Geometry tab (`selection_memo`).
pub(super) fn account(world: &World, src: &SrcRef) -> (Vec<String>, Option<String>) {
    match resolve(world, src) {
        Ok((loops, runs, _)) => (vec![format!("DXF sketch laser: {} closed contour(s), {} open run(s)", loops.len(), runs.len())], None),
        Err(GenError::Invalid(why) | GenError::Empty(why)) => (Vec::new(), Some(why)),
        Err(other) => (Vec::new(), Some(other.to_string())),
    }
}
