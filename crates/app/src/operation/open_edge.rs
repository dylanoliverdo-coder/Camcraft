//! The open edges of a picked 2D Pocket (#5185): where no part material
//! stands beyond an edge of the picked area, the edge is open and the
//! cutter passes it; an edge with material beyond it is a wall.
//!
//! Provenance: the open pocket of general 2.5D machining practice (walls
//! bound the cut, an open side is passed by the tool), read with this
//! module's parent's own island law; our own design, no vendor material
//! consulted.
//!
//! The planner erodes its region by the radius plus the stock to leave,
//! so a region that IS the floor keeps the cutter's edge inside the
//! floor on every side: along an open edge it leaves a skin as thick as
//! the stock to leave, and the material in the corners where a wall
//! meets the open edge. The law here grows the picked region past its
//! outer edges by `1.5 r + stock to leave`, and takes ALL the part material
//! standing above the cut planes out of the growth (the setup's other
//! parts included). Along a wall the growth is all material, and
//! nothing is added. Along an open edge the growth is air (or stock),
//! so the tool centre passes the edge by half a radius (the cutter by
//! one and a half), and the stock to leave holds on the walls only. The
//! erosion keeps the cutter the radius plus the stock to leave away from
//! the end of each wall, as it does along the wall. The pass is under a
//! radius on purpose: a centre a full radius past the edge could ride
//! round the end of a wall and along the part's outer face.
//!
//! A pocket has a wall: the law runs only where part material stands on
//! some of the picked outline. A picked face with no wall at all (the
//! top of a slab or of a boss) is a boundary the user drew, not an open
//! pocket, and stays as picked - so does every law that reads its
//! corners (corner relief against the stock outline).
//!
//! A region with no open edge is returned as it is, byte for byte. The
//! law stands down where the operation's Boundary settings are edited
//! (they say where the tool goes), for an open-edge band (#1735, its
//! lane law), and for every source but picks on a part. #5181: a 3D
//! Pocket kept to its picked faces (#5184) takes the same law
//! (`past_open_picks`); #5678: it keeps the law where its one Boundary
//! edit is a positive offset, which grows the picks' footprint
//! (`grown_by_offset`). Where the floor has an open notch narrower than
//! the cutter, the growth would let the op cut its mouth from the air
//! and leave the rest: both laws refuse that by name instead
//! (`refuse_narrow_notch`).

use super::boundary_reach::connected_to;
use super::*;

/// Below this (mm^2) the growth is tessellation noise along a wall.
const BAND_AREA_MIN: f64 = 1e-4;
/// Half the width (mm) under which a strip of growth along a wall is
/// noise between the picked ring and the part's section, not an open
/// edge: the growth is opened by this much.
const WALL_NOISE: f64 = 0.02;
/// How far (mm) the growth laps over the region, so the two unite with
/// no hairline between them.
const LAP: f64 = 1e-3;
/// How far the tool centre passes an open edge, in tool radii. Under 1:
/// see the module text.
pub(super) const OPEN_PASS_PER_R: f64 = 0.5;
/// The growth keeps this far (mm) off the part material: the planner
/// erodes with chorded arcs, and a chord about the sharp end of a wall
/// would cut inside the arc by its sagitta.
const WALL_END_GUARD: f64 = 0.01;
/// The width (mm) of the rim just outside the picked outline where part
/// material is a wall of the pocket.
const WALL_RIM: f64 = 0.1;
/// #5181: floor left uncut this far past the cutter's sweep, in cutter
/// radii (plus the stock to leave), is a notch the cutter cannot enter.
/// Above the 0.41 of a 90 degree corner's cusp.
const REST_DEPTH_PER_R: f64 = 0.5;
/// Below this (mm^2) rest material is noise of the chorded offsets.
const REST_AREA_MIN: f64 = 1e-3;
/// #5181: shallow rest whose picked boundary turns inward this much
/// (radians, 135 degrees) is the end of a notch, not a corner's cusp:
/// between the 96 degrees of the sharpest corner the depth law passes
/// and the 180 degrees of a notch's end.
const NOTCH_TURN: f64 = 0.75 * std::f64::consts::PI;
/// How near (mm) a vertex of the picked boundary is to a piece of rest
/// to count as in it: the vertex lies on the piece's edge.
const VERTEX_NEAR: f64 = 0.01;
/// How far (mm) past an edge of the picked floor a probe tells a wall
/// (outside the grown floor) from an open edge (the air it grows into).
const EDGE_PROBE: f64 = 0.02;
/// A cutter this much (mm) narrower than the tool that clears a piece
/// of shallow rest makes it a notch: under it, the rest is the chords
/// of a round end a little wider than the tool.
const WIDTH_SLACK: f64 = 0.02;
/// The share of a corner's cusp a narrower cutter may still leave in a
/// piece of rest when it enters the piece (`fit_width`).
const FIT_SHARE: f64 = 0.5;
/// Bisection steps for the width of a shallow notch: the error is
/// `reach / 2^10`.
const FIT_STEPS: usize = 10;

/// `picked` (the selection region of `op`) grown past its open edges
/// for a tool of radius `tool_r`; `picked` itself where the law stands
/// down or finds no open edge. An error of the reads is the region's.
pub(super) fn past_open_edges(
    world: &World,
    op: &Operation,
    tool_r: f64,
    picked: Option<Result<Region, GenError>>,
) -> Option<Result<Region, GenError>> {
    let Some(Ok(region)) = picked else {
        return picked;
    };
    Some(grown(world, op, tool_r, &region).map(|g| g.unwrap_or(region)))
}

/// The grown region, or `None` for "as picked".
fn grown(world: &World, op: &Operation, tool_r: f64, region: &Region) -> Result<Option<Region>, GenError> {
    let (OpParams::Pocket { stock_to_leave, .. }, SrcRef::Selection(items)) = (&op.params, &op.src) else {
        return Ok(None);
    };
    if op.area.has_boundary_edits() || op.params.tilt().is_some() {
        return Ok(None);
    }
    let reach = (1.0 + OPEN_PASS_PER_R) * tool_r + stock_to_leave.max(0.0);
    if !(tool_r.is_finite() && tool_r > 0.0 && reach.is_finite()) {
        // The generator refuses the tool or the leave by name.
        return Ok(None);
    }
    let setup = op.setup.as_deref();
    let Some((part, planes)) = pocket_ladder(world, setup, items, &op.params)? else {
        return Ok(None);
    };
    if super::open_band::lane(world, op)?.is_some() {
        return Ok(None);
    }
    let mut blocked = standing(&part, &planes)?;
    let others = crate::setup_align::parts_facets_in(world, setup);
    if !others.is_empty() {
        blocked = blocked.union(&standing(&others, &planes)?)?;
    }
    let all = grow_past_open(region, &blocked, reach)?;
    if let Some(all) = &all {
        refuse_narrow_notch(region, all, tool_r, *stock_to_leave)?;
    }
    Ok(all)
}

/// #5181: the same law for a 3D Pocket kept to its picked faces (#5184).
/// `region` (the silhouette cut down to the picks' footprint) grows past
/// its open edges, read against the part material of `facets` and of
/// the setup's other parts (`neighbours`) standing above `floor`, the
/// lowest Z of the picks. The per-level erosion then lets the centre
/// pass an open edge by half a radius, as on a 2D pick; a footprint with
/// no open edge or no wall is returned as it is. The level law still
/// sections the model at every plane, so the growth only adds air.
/// `offset_grown` (#5678): the footprint grown by a positive Boundary
/// offset (`grown_by_offset`), which the caller unites with the result.
/// The narrow-notch refusal reads the cutter's room in both growths, the
/// part material still taken out: an open ledge that the offset makes
/// wide enough for the cutter is cleared, a walled notch is still
/// refused.
pub(super) fn past_open_picks(
    region: Region,
    facets: &[Triangle],
    neighbours: &[Triangle],
    floor: f64,
    tool_r: f64,
    leave: f64,
    offset_grown: Option<&Region>,
) -> Result<Region, GenError> {
    let reach = (1.0 + OPEN_PASS_PER_R) * tool_r + leave.max(0.0);
    if !(tool_r.is_finite() && tool_r > 0.0 && reach.is_finite() && floor.is_finite()) {
        // The generator refuses the tool or the leave by name.
        return Ok(region);
    }
    let mut blocked = standing(facets, &[floor])?;
    if !neighbours.is_empty() {
        blocked = blocked.union(&standing(neighbours, &[floor])?)?;
    }
    match grow_past_open(&region, &blocked, reach)? {
        Some(all) => {
            let room = match offset_grown {
                Some(grown) => all.union(&grown.difference(&blocked)?)?,
                None => all.clone(),
            };
            refuse_narrow_notch(&region, &room, tool_r, leave)?;
            Ok(all)
        }
        None => Ok(region),
    }
}

/// #5678: the picked `footprint` of a 3D Pocket grown by a positive
/// Boundary offset (`grow`: mm and corner style), inside `area` (the
/// region that the area controls give: the silhouette under the same
/// offset, so never more than the whole-model clear of this offset). The
/// material of the setup's other parts (`neighbours`) standing above
/// `floor` is taken out. The level law still sections the picked model
/// at every plane, so a wall holds the cutter where it held it before.
pub(super) fn grown_by_offset(
    area: &Region,
    footprint: &Region,
    grow: (f64, super::types::CornerStyle),
    neighbours: &[Triangle],
    floor: f64,
) -> Result<Region, GenError> {
    let grown = super::boundary::grow(footprint, grow.0, grow.1)?.intersect(area)?;
    if neighbours.is_empty() {
        return Ok(grown);
    }
    Ok(grown.difference(&standing(neighbours, &[floor])?.offset(WALL_END_GUARD)?)?)
}

/// #5181: a picked floor that the cutter cannot enter is refused by
/// name, never cut from its mouth only. `picked` is the floor as picked,
/// `grown` the same floor past its open edges. The cutter (with the
/// stock to leave) sweeps `grown` opened by `tool_r + leave`; floor left
/// outside that sweep and deeper than `REST_DEPTH_PER_R` of it from the
/// sweep is a notch narrower than the tool, and the op is refused with
/// the notch's width. Shallower rest is the cusp a round cutter leaves
/// in an inside corner (a 90 degree corner leaves 0.41 of it), which no
/// pocket reports.
pub(super) fn refuse_narrow_notch(picked: &Region, grown: &Region, tool_r: f64, leave: f64) -> Result<(), GenError> {
    let reach = tool_r + leave.max(0.0);
    if !(reach.is_finite() && reach > 0.0) {
        return Ok(());
    }
    let sweep = grown.offset(-reach)?.offset(reach)?;
    let left = picked.difference(&sweep)?;
    if left.area().abs() < REST_AREA_MIN {
        return Ok(());
    }
    let deep = left.difference(&sweep.offset(REST_DEPTH_PER_R * reach)?)?;
    let (notch, width) = if deep.area().abs() >= REST_AREA_MIN {
        let mut notch = Region::empty();
        for piece in rest_pieces(&left)? {
            if piece.intersect(&deep)?.area().abs() >= REST_AREA_MIN {
                notch = notch.union(&piece)?;
            }
        }
        let width = fit_width(grown, &notch, reach)?;
        (notch, width)
    } else {
        // Shallow rest: a corner's cusp, the chords of a round end, or
        // the end of a notch that is short or only a little narrower than
        // the tool (PR #5293 audit: 2.8 x 1.6 with 3 mm leaves 0.66 mm,
        // under the depth above).
        match notch_ends(picked, grown, &left, reach)? {
            Some(found) => found,
            None => return Ok(()),
        }
    };
    let stock = if leave > 0.0 { format!(" with {leave:.3} mm of stock to leave on each side") } else { String::new() };
    Err(GenError::Invalid(format!(
        "an open notch of the picked floor is about {width:.1} mm wide, narrower than the {:.3} mm tool{stock}: the cutter cannot enter it and would leave {:.2} mm^2 of the floor uncut - use a smaller tool, or leave the notch out of the selection",
        2.0 * tool_r,
        notch.area().abs()
    )))
}

/// #5181: the pieces of the rest `left` that are the end of a notch
/// narrower than the cutter, with the notch's width (mm), or `None`.
/// Two tests, both needed (the review of PR #5293 on head 552a108e6):
/// - shape: the walls of the picked floor inside the piece turn inward
///   by `NOTCH_TURN` or more in sum. The two walls of a notch and its
///   end (square, round or slanted) turn 180 degrees; a single inside
///   corner that the depth law passes (84 degrees or wider) turns 96
///   degrees at most. A turn onto an open edge is not a wall's turn: the
///   floor goes on into the air there (`wall_turn`).
/// - width: the widest cutter that enters the piece (`fit_width`) is
///   narrower than this one by more than `WIDTH_SLACK`. The rest of the
///   chords of a round end a little wider than the tool goes with a
///   cutter a hair smaller, and is no notch.
fn notch_ends(picked: &Region, grown: &Region, left: &Region, reach: f64) -> Result<Option<(Region, f64)>, GenError> {
    let mut found = Region::empty();
    let mut width = f64::INFINITY;
    for piece in rest_pieces(left)? {
        if piece.area().abs() < REST_AREA_MIN {
            continue;
        }
        let near = piece.offset(VERTEX_NEAR)?;
        if wall_turn(picked, grown, &near) < NOTCH_TURN {
            continue;
        }
        let fit = fit_width(grown, &piece, reach)?;
        if fit < 2.0 * reach - WIDTH_SLACK {
            found = found.union(&piece)?;
            width = width.min(fit);
        }
    }
    Ok((!found.is_empty() && width.is_finite()).then_some((found, width)))
}

/// The pieces of the rest `region`, each an outer loop with its holes.
/// A boolean result can hold a loop that touches itself (PR #5293
/// review: 3.3 x 2.0 with 3 mm); `Region::from_slices` reads it as the
/// lobes it bounds, where `Region::new` would refuse it as a sketch.
fn rest_pieces(region: &Region) -> Result<Vec<Region>, GenError> {
    let mut pieces = Vec::new();
    for outer in region.loops().iter().filter(|l| l.is_ccw()) {
        let shell = Region::from_slices(vec![outer.clone()])?;
        pieces.push(region.intersect(&shell)?);
    }
    Ok(pieces)
}

/// The sum (radians) of the inward turns of the walls of `picked` at
/// its vertices inside `near`. The loops of a region keep the floor on
/// their left (outer loops CCW, holes CW), so a left turn is a corner
/// that a round cutter cannot fill; a right turn (round an island) is
/// not counted. A vertex counts only where both its edges are walls:
/// the floor's side of an open edge lies in `grown` (air).
fn wall_turn(picked: &Region, grown: &Region, near: &Region) -> f64 {
    let wall = |a: Point2, b: Point2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        if !(len.is_finite() && len > 0.0) {
            return false;
        }
        // Just off the edge on its right: outside the picked floor.
        let probe = Point2::new(0.5 * (a.x + b.x) + EDGE_PROBE * dy / len, 0.5 * (a.y + b.y) - EDGE_PROBE * dx / len);
        !grown.contains(probe)
    };
    let mut sum = 0.0;
    for l in picked.loops() {
        let p = l.points();
        let n = p.len();
        for i in 0..n {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            if !near.contains(b) || !wall(a, b) || !wall(b, c) {
                continue;
            }
            let (ux, uy, vx, vy) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
            let turn = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
            if turn.is_finite() && turn > 0.0 {
                sum += turn;
            }
        }
    }
    sum
}

/// The width (mm, at most `2 * reach`) of the widest cutter that enters
/// the rest `piece` of `grown`, by bisection on its radius `r`: the
/// cutter enters where the rest it leaves in `piece` is at most
/// `FIT_SHARE` of the rest a corner would leave, `(r / reach)^2` of
/// `piece` (a corner's cusp scales with the cutter; the end of a notch
/// is gone once the cutter fits between its walls). So a corner reads
/// as the full width, and a notch reads as its own width.
fn fit_width(grown: &Region, piece: &Region, reach: f64) -> Result<f64, GenError> {
    let whole = piece.area().abs();
    let (mut lo, mut hi) = (0.0, reach);
    for _ in 0..FIT_STEPS {
        let mid = 0.5 * (lo + hi);
        let sweep = grown.offset(-mid)?.offset(mid)?;
        let rest = piece.difference(&sweep)?.area().abs();
        let scale = mid / reach;
        if rest <= FIT_SHARE * scale * scale * whole {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(2.0 * lo)
}

/// All the part material of `facets` standing above each of `planes`.
fn standing(facets: &[Triangle], planes: &[f64]) -> Result<Region, GenError> {
    let mut all = Region::empty();
    for &z in planes {
        all = all.union(&slice::material_overhead(facets, z).map_err(from_slice)?)?;
    }
    Ok(all)
}

/// The law itself, world-free: `region` united with its growth by
/// `reach` past its outer edges, `blocked` taken out of the growth.
/// `None` when no growth is left (every outer edge is a wall, or the
/// growth lies beyond one) and when no part material stands on the
/// outline (a face with no wall).
pub(super) fn grow_past_open(region: &Region, blocked: &Region, reach: f64) -> Result<Option<Region>, GenError> {
    let shells: Vec<Loop> = region.loops().iter().filter(|l| l.is_ccw()).cloned().collect();
    if shells.is_empty() || !(reach.is_finite() && reach > 2.0 * WALL_NOISE) {
        return Ok(None);
    }
    let filled = Region::union_all(shells)?;
    // No wall on the outline: a face, not a pocket.
    let rim = filled.offset(WALL_RIM)?.difference(&filled)?;
    if rim.intersect(blocked)?.area().abs() < BAND_AREA_MIN {
        return Ok(None);
    }
    let band = filled.offset(reach)?.difference(&filled)?.difference(blocked)?;
    // Opened: a strip thinner than the noise goes, an open edge's band
    // (as wide as the reach) stays.
    let band = band.offset(-WALL_NOISE)?.offset(WALL_NOISE)?.difference(blocked)?;
    if band.area().abs() < BAND_AREA_MIN {
        return Ok(None);
    }
    let lapped = band.offset(LAP)?.difference(&blocked.offset(WALL_END_GUARD)?)?;
    // A piece of growth beyond a thin wall touches no picked area: it is
    // not this pocket's to cut.
    let all = connected_to(&region.union(&lapped)?, region)?;
    Ok(((all.area().abs() - region.area().abs()).abs() >= BAND_AREA_MIN).then_some(all))
}

#[cfg(test)]
#[path = "open_edge_tests.rs"]
mod tests;
