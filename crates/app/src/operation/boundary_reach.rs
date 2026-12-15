//! Step 5 of the area-controls law, the reach past the outer edge: the
//! containment that lets a clearing tool pass the outer edge of its area
//! (#2232), and the connected pieces of a grown area (extension never
//! jumps to a pocket of reach the area does not touch). Split from the
//! pure law in `boundary` (the 400-line law).
//!
//! Provenance: our own design notes; the region booleans and offsets are
//! the clipper2 bridge (`geo2d`). No vendor material consulted.

use super::boundary::grow;
use super::*;

/// Below this (mm^2) an area is nothing - the island law's noise floor.
const AREA_EPS: f64 = 1e-4;

/// The erosion (mm) under which a piece of the part outside the holes of
/// the containment's area is a slicing sliver, not a notch (#6572).
const NOTCH_SLIVER: f64 = 0.01;

/// Containment past the edge (user hand test 2026-11-06; #2232): let a
/// clearing tool pass the outer edge only (keeping selection holes out
/// and dropping unreached voids). With setup stock (`stock_reach`),
/// `Outside` clears out to `stock + 2r` unless walls enclose `pre`.
///
/// #6572: `part` is the part material that the island law does not take
/// out again (a whole-part source). Where the part touches or crosses
/// the outer edge of `pre` (stock flush with the part, or short of it),
/// the part is a notch of the outer loop, not a hole of it: the grown
/// shell and the stock reach would flood it. That part material joins
/// `holes`, so the tool never passes the edge into it.
pub(super) fn reach_past_edge(
    pre: &Region,
    d: f64,
    stock_reach: Option<&Region>,
    part: Option<&Region>,
    islands: &dyn Fn(Region) -> Result<Region, GenError>,
) -> Result<Region, GenError> {
    let shells: Vec<Loop> = pre.loops().iter().filter(|l| l.is_ccw()).cloned().collect();
    let filled = Region::union_all(shells)?;
    let mut holes = filled.difference(pre)?;
    if let Some(p) = part {
        let open = p.difference(pre)?.difference(&holes)?;
        // The two slicings of one wall leave slivers; only a real piece
        // of the part outside the holes moves the answer.
        if open.offset(-NOTCH_SLIVER)?.area().abs() > AREA_EPS {
            holes = holes.union(&open)?;
        }
    }
    let local_grown = grow(&filled, d, CornerStyle::Round)?.difference(&holes)?;
    let band = local_grown.difference(pre)?;
    let pick = |cand: Region| -> Result<(Region, Region), GenError> {
        let area = islands(cand)?;
        Ok((connected_to(&area, &band)?, area))
    };
    if let Some(sr) = stock_reach {
        let pre_free = islands(pre.clone())?;
        let rim = islands(grow(&filled, 1e-2, CornerStyle::Round)?.difference(&filled)?)?;
        if pre_free.area().abs() > AREA_EPS && rim.area().abs() <= AREA_EPS {
            return Ok(pre_free);
        }
        let (reached, _) = pick(local_grown.union(sr)?.difference(&holes)?)?;
        if reached.area().abs() > AREA_EPS { return Ok(reached); }
    }
    let (reached, area) = pick(local_grown)?;
    Ok(if reached.area().abs() > AREA_EPS { reached } else { area })
}

/// The pieces of `all` that overlap `seed` - extension never jumps to a
/// pocket of reach the original area does not touch.
pub(super) fn connected_to(all: &Region, seed: &Region) -> Result<Region, GenError> {
    let outers: Vec<&Loop> = all.loops().iter().filter(|l| l.is_ccw()).collect();
    let mut kept: Vec<Loop> = Vec::new();
    for o in outers {
        let one = Region::new(vec![o.clone()])?;
        if one.intersect(seed)?.area().abs() > AREA_EPS {
            kept.push(o.clone());
        }
    }
    let shells = Region::new(kept.clone())?;
    for h in all.loops().iter().filter(|l| !l.is_ccw()) {
        if h.points().first().is_some_and(|p| shells.contains(*p)) {
            kept.push(h.clone());
        }
    }
    Ok(Region::new(kept)?)
}
