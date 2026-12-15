//! #4081: the contours of a Laser Profile whose source is a whole placed
//! DXF profile - every chain of the sketch, through its placement, as
//! world XY rings and open runs. The kerf side of each ring comes from
//! the nesting of the rings in the generator (no solid model).
//! Provenance: original CamCraft code over our own sketch chains and
//! placement; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::geo2d::{Loop, Point2};
use crate::machining2d::{AutoSide, GenError};

use super::SrcRef;
use super::contour_sketch_pick::{transform_chain_pts, visit_src_chains};
use super::selection::SelectionGeometry;

/// The chord tolerance a chain's arcs are sampled at, in mm.
const CHORD: f64 = 0.005;

/// Every chain of the whole DXF profile `src` names, placed; `None` when
/// `src` names no DXF profile (a solid's silhouette is cut instead).
pub(super) fn whole_profile(world: &World, src: &SrcRef) -> Option<Result<SelectionGeometry, GenError>> {
    if !matches!(src, SrcRef::Entity(_)) || crate::sketch_model::source_profiles(world, src).is_empty() {
        return None;
    }
    let mut loops: Vec<Loop> = Vec::new();
    let mut runs: Vec<Vec<Point2>> = Vec::new();
    let read = visit_src_chains(world, src, |name, pose, chain, label| {
        let Some(pose) = pose else {
            return Err(GenError::Invalid(format!("DXF profile '{name}' has no stock to lie on - set up stock first")));
        };
        let mut pts = transform_chain_pts(pose, &chain.sample(CHORD))?;
        if !chain.is_closed() {
            runs.push(pts);
            return Ok(());
        }
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        let ring = Loop::new(pts)
            .map_err(|e| GenError::Invalid(format!("laser profile: {label} of DXF profile '{name}' is not a cuttable ring: {e}")))?;
        loops.push(ring);
        Ok(())
    });
    Some(read.map(|()| (loops, runs, AutoSide::Undecided("a laser profile reads the side from the nesting of its rings".into()))))
}
