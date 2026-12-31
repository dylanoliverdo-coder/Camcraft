//! #10214: a closed chain's contour that stays clear of the other closed
//! contours of its drawing. The contour is planned as before and its path is
//! read against those walls. Only a path that enters one is planned again, with
//! the walls fenced out of the air its entry, leads and links may use. A path
//! that still enters a wall is refused by the name of the wall.
//!
//! Provenance: our own design (docs/decisions/10214-entry-clear-of-islands.md)
//! over the existing region offsets and wall check. No vendor material consulted.

use camcraft_sim::verify::AvoidSpec;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region, segments_cross};
use crate::geometry::Point3;

use super::contour::{ContourParams, PreparedBand, Side};
use super::contour_avoid::contour_avoid_kept;
use super::contour_chain_room::{SidedWall, sided_chain_path_clear};
use super::contour_parts::closed_contour;
use super::contour_region::contour_kept;
use super::face::GenError;

/// What the fence adds to the tool radius, over the chords of the walls (mm).
const FENCE_PAD: f64 = 0.02;
/// A wall that stands less than this in the air of a cut is the cut's own wall
/// drawn twice, or an edge that the two contours share (mm).
const SAME_WALL: f64 = 0.05;
/// The chords of an arc where two feeds are read for a crossing (mm).
const CHORD: f64 = 0.005;

/// One other closed contour of the drawing: its closed walk and its box.
#[derive(Clone, Debug)]
pub struct KeepWall {
    wall: SidedWall,
    lo: Point2,
    hi: Point2,
}

impl KeepWall {
    /// The wall of a closed contour. `pts` need not repeat the first point;
    /// `error` bounds how far its chords stand from the drawn curve.
    #[must_use]
    pub fn closed(label: String, mut pts: Vec<Point2>, error: f64) -> Self {
        if let (Some(&first), Some(&last)) = (pts.first(), pts.last())
            && (first.x != last.x || first.y != last.y)
        {
            pts.push(first);
        }
        let (lo, hi) = pts.iter().fold(
            (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY)),
            |(lo, hi), p| (Point2::new(lo.x.min(p.x), lo.y.min(p.y)), Point2::new(hi.x.max(p.x), hi.y.max(p.y))),
        );
        Self { wall: SidedWall { label, pts, error }, lo, hi }
    }

    fn region(&self) -> Result<Region, GenError> {
        Ok(Region::new(vec![Loop::new(self.wall.pts.clone())?])?)
    }

    /// Does the box of `m` come nearer than `d` to the box of the wall?
    fn near(&self, m: &Move, d: f64) -> bool {
        // An arc leaves the box of its ends by less than its diameter.
        let d = d + m.arc.map_or(0.0, |arc| 2.0 * arc.radius_sweep(m.from, m.to).0);
        m.from.x.min(m.to.x) - d <= self.hi.x && m.from.x.max(m.to.x) + d >= self.lo.x
            && m.from.y.min(m.to.y) - d <= self.hi.y && m.from.y.max(m.to.y) + d >= self.lo.y
    }
}

/// The walls that one cut keeps clear of. `own` is the place of the cut's own
/// contour in `walls`, if it is there: it saves the work to read it, no more.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeepClear<'a> {
    pub walls: &'a [KeepWall],
    pub own: Option<usize>,
}

impl<'a> KeepClear<'a> {
    fn others(self) -> impl Iterator<Item = &'a KeepWall> {
        self.walls.iter().enumerate().filter(move |(i, _)| self.own != Some(*i)).map(|(_, wall)| wall)
    }
}

/// What a second plan takes out of the air of a cut: the walls near it, and the
/// feeds of the chains that are cut before it.
#[derive(Default)]
pub(super) struct Fence<'a> {
    walls: Vec<&'a KeepWall>,
    cuts: Vec<(Point2, Point2)>,
}

/// [`closed_contour`] that stays clear of `keep`. A path that is clear as it
/// stands is returned as it stands.
pub fn closed_contour_clear(
    region: &Region,
    p: &ContourParams,
    avoid: Option<&AvoidSpec>,
    keep: KeepClear<'_>,
) -> Result<Toolpath, GenError> {
    let path = closed_contour(region, p, avoid)?;
    match entered(&path, region, p, keep)? {
        Some(_) => plan_again(&path, region, p, avoid, keep, Vec::new()),
        None => Ok(path),
    }
}

/// `path`, or the same cut with its leads and links clear of the feeds of
/// `before`, the chains that are cut before it. Two feeds that cross at one
/// depth hold the post, so a cut with no such room keeps its path and its hold.
/// Only a cut with a wall of `keep` in its air is planned again.
pub fn clear_of_cuts(
    path: Toolpath,
    region: &Region,
    p: &ContourParams,
    avoid: Option<&AvoidSpec>,
    keep: KeepClear<'_>,
    before: &[Move],
) -> Result<Toolpath, GenError> {
    if keep.walls.is_empty() {
        return Ok(path);
    }
    let cuts = feeds_near(&path, before);
    if !crosses_any(&path, &cuts) {
        return Ok(path);
    }
    let mut beside = false;
    for wall in keep.others() {
        beside = beside || in_the_air(region, p.side, wall)?;
    }
    if !beside {
        return Ok(path);
    }
    let flat = cuts.iter().map(|(a, b)| (Point2::new(a.x, a.y), Point2::new(b.x, b.y))).collect();
    match plan_again(&path, region, p, avoid, keep, flat) {
        Ok(next) if !crosses_any(&next, &cuts) => Ok(next),
        Err(GenError::Cancelled) => Err(GenError::Cancelled),
        _ => Ok(path),
    }
}

/// The second plan of the cut of `path`, with the walls near it fenced off. Each
/// near wall counts, not only the one that the path entered: the new entry must
/// not go from one wall into the next.
fn plan_again(
    path: &Toolpath,
    region: &Region,
    p: &ContourParams,
    avoid: Option<&AvoidSpec>,
    keep: KeepClear<'_>,
    cuts: Vec<(Point2, Point2)>,
) -> Result<Toolpath, GenError> {
    let mut fence = Fence { walls: Vec::new(), cuts };
    for wall in keep.others() {
        let near = path.moves.iter().any(|m| m.kind != MoveKind::Rapid && wall.near(m, 2.0 * p.tool_diameter));
        if near && in_the_air(region, p.side, wall)? {
            fence.walls.push(wall);
        }
    }
    let next = match avoid {
        Some(spec) => contour_avoid_kept(region, p, spec, &fence),
        None => contour_kept(region, p, &fence),
    }?;
    match entered(&next, region, p, keep)? {
        Some(error) => Err(error),
        None => Ok(next),
    }
}

/// The refusal for the first wall that `path` enters.
fn entered(path: &Toolpath, region: &Region, p: &ContourParams, keep: KeepClear<'_>) -> Result<Option<GenError>, GenError> {
    for wall in keep.others() {
        if let Some(error) = enters(path, wall, p)
            && in_the_air(region, p.side, wall)?
        {
            return Ok(Some(error));
        }
    }
    Ok(None)
}

/// The chords of the feeds of `before` that the box of `path` meets.
fn feeds_near(path: &Toolpath, before: &[Move]) -> Vec<(Point3, Point3)> {
    let own = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(CHORD));
    let walk: Vec<Point2> = own.flat_map(|(a, b)| [Point2::new(a.x, a.y), Point2::new(b.x, b.y)]).collect();
    let all = KeepWall::closed(String::new(), walk, 0.0);
    before.iter().filter(|m| m.kind != MoveKind::Rapid && all.near(m, 0.0)).flat_map(|m| m.segments3(CHORD)).collect()
}

/// Does a feed of `path` cross one of `cuts` at a depth that they share?
fn crosses_any(path: &Toolpath, cuts: &[(Point3, Point3)]) -> bool {
    let flat = |p: Point3| Point2::new(p.x, p.y);
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(CHORD)).any(|(a, b)| {
        cuts.iter().any(|&(c, d)| {
            a.z.min(b.z) <= c.z.max(d.z) && c.z.min(d.z) <= a.z.max(b.z) && segments_cross(flat(a), flat(b), flat(c), flat(d))
        })
    })
}

/// The refusal of a path that comes nearer to `wall` than the tool radius, in
/// the material.
fn enters(path: &Toolpath, wall: &KeepWall, p: &ContourParams) -> Option<GenError> {
    let distance = p.tool_diameter * 0.5;
    let near: Vec<Move> = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && wall.near(m, distance)).cloned().collect();
    if near.is_empty() {
        return None;
    }
    let top = p.links.approach.entry_top(p.top_z);
    let error = sided_chain_path_clear(&Toolpath::new(near), std::slice::from_ref(&wall.wall), distance, top).err()?;
    Some(error.without_ghost().map_msg(|_| {
        format!(
            "the cut has no room beside {}: the entry, a lead, a link or the pass itself would cut into that contour - \
             use a smaller tool, a shorter lead or a different entry, or take that contour out of the drawing if nothing stays there",
            wall.wall.label
        )
    }).with_ghost_moves(&path.moves))
}

/// Does `wall` stand in the air of a cut of `region`, where its entry and its
/// leads go? A hole of the kept part does not, and neither does the cut's own
/// wall drawn a second time.
fn in_the_air(region: &Region, side: Side, wall: &KeepWall) -> Result<bool, GenError> {
    let other = wall.region()?;
    if side == Side::Inside {
        let air = region.offset(-SAME_WALL)?;
        // A contour round all of the air has no wall in it.
        return Ok(!air.intersect(&other)?.is_empty() && !air.difference(&other)?.is_empty());
    }
    Ok(!other.difference(&region.offset(SAME_WALL)?)?.is_empty())
}

/// Take the tool radius round each wall, and each feed of `fence`, out of the air of `band`: out of the
/// region that the inside cut stays in, or into the region that the outside
/// cut stays out of. The rings of the band stay as they are.
pub(super) fn fence_band(band: &mut PreparedBand, p: &ContourParams, fence: &Fence<'_>) -> Result<(), GenError> {
    let d = p.tool_diameter * 0.5 + FENCE_PAD;
    for wall in &fence.walls {
        let solid = wall.region()?;
        if p.side == Side::Inside {
            band.center = band.center.difference(&solid.offset(d)?)?;
        } else if surrounds(&solid, &band.center) {
            // The cut stands in this contour, for example in a window.
            band.center = band.center.union(&outside_of(&solid.offset(-d)?, wall, p)?)?;
        } else {
            band.center = band.center.union(&solid.offset(d)?)?;
        }
    }
    for &(a, b) in &fence.cuts {
        let strip = strip(a, b)?;
        band.center = if p.side == Side::Inside { band.center.difference(&strip)? } else { band.center.union(&strip)? };
    }
    Ok(())
}

/// A thin box round the chord `a`-`b`.
fn strip(a: Point2, b: Point2) -> Result<Region, GenError> {
    let len = (b.x - a.x).hypot(b.y - a.y);
    let (ux, uy) = if len > 0.0 { ((b.x - a.x) / len * FENCE_PAD, (b.y - a.y) / len * FENCE_PAD) } else { (FENCE_PAD, 0.0) };
    let at = |p: Point2, along: f64, side: f64| Point2::new(p.x + along * ux - side * uy, p.y + along * uy + side * ux);
    Ok(Region::new(vec![Loop::new(vec![at(a, -1.0, -1.0), at(b, 1.0, -1.0), at(b, 1.0, 1.0), at(a, -1.0, 1.0)])?])?)
}

/// Does `solid` go round the kept region `center`, which the tool radius grew?
fn surrounds(solid: &Region, center: &Region) -> bool {
    center.loops().iter().max_by(|a, b| a.area().total_cmp(&b.area()))
        .is_some_and(|outer| outer.points().iter().filter(|p| solid.contains(**p)).count() * 2 > outer.points().len())
}

/// All that is not `room`, in a box that no lead of the cut leaves.
fn outside_of(room: &Region, wall: &KeepWall, p: &ContourParams) -> Result<Region, GenError> {
    let far = 100.0 * p.tool_diameter + (wall.hi.x - wall.lo.x).max(wall.hi.y - wall.lo.y);
    let (a, b) = (Point2::new(wall.lo.x - far, wall.lo.y - far), Point2::new(wall.hi.x + far, wall.hi.y + far));
    let all = Region::new(vec![Loop::new(vec![a, Point2::new(b.x, a.y), b, Point2::new(a.x, b.y)])?])?;
    Ok(all.difference(room)?)
}
