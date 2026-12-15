//! Provenance: which holes of a level's forbidden-center region the ring ladder rides for finishing3d::rings (#5696).

use crate::geo2d::{Loop, Region};
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::super::grid::SupSet;
use super::super::params::{Finish3DParams, FinishPattern};
use super::super::support::closest_pt_tri;

/// The loops that the ladder rides at tip `z_tip`, largest first, each
/// with `true` for a hole of the region that it rides.
///
/// A kind that rides the outside only (`inside = Some(kind)`) keeps the
/// law of `ring_holes::outer_loops` as it is: no hole is ridden, and an
/// inside wall open from above refuses the level by name (#5643).
/// Otherwise the outer loops are ridden, and for the waterline pattern
/// also each hole with a wall or a chamfer under the ball (`on_a_wall`).
/// The ladder column-trims a hole that it keeps, which drops a buried
/// wavefront. A raster's ring tail keeps its outer rings only: there a
/// hole is the raster's own to cross or hop (#2431).
pub(super) fn level_loops<'a>(
    region: &'a Region,
    p: &Finish3DParams,
    sups: &SupSet,
    z_tip: f64,
    inside: Option<&str>,
) -> Result<Vec<(&'a Loop, bool)>, GenError> {
    if inside.is_some() {
        let outer = super::super::ring_holes::outer_loops(region, p, sups, z_tip, inside)?;
        return Ok(outer.into_iter().map(|l| (l, false)).collect());
    }
    let cz = z_tip + p.tool_diameter * 0.5;
    let ride_openings = matches!(p.pattern, FinishPattern::Waterline);
    let mut loops: Vec<(&Loop, bool)> = region
        .loops()
        .iter()
        .filter_map(|l| {
            if l.is_ccw() {
                Some((l, false))
            } else {
                (ride_openings && on_a_wall(l, cz, sups)).then_some((l, true))
            }
        })
        .collect();
    loops.sort_by(|a, b| b.0.area().abs().total_cmp(&a.0.area().abs()));
    Ok(loops)
}

/// Above this sky-normal height a facet is a flat or a gentle slope, not
/// the wall or the chamfer of an opening.
const WALL_MZ: f64 = 0.95;

/// Whether a ball centered at `c`, a radius off the model, rests on a
/// FACE that is not a flat: its nearest facet is met along that facet's
/// own normal (a wall, a chamfer). A ball that only leans on an edge -
/// the rim of a hole it cannot enter, the lip of a pocket - meets no
/// facet that way.
fn rests_on_a_wall(c: Point3, sups: &SupSet) -> bool {
    let mut best: Option<(f64, bool)> = None;
    for s in sups.near(c.x, c.y) {
        if c.x < s.xmin || c.x > s.xmax || c.y < s.ymin || c.y > s.ymax {
            continue;
        }
        let q = closest_pt_tri(c, &s.tri);
        let (dx, dy, dz) = (c.x - q.x, c.y - q.y, c.z - q.z);
        let d2 = dx * dx + dy * dy + dz * dz;
        if best.is_none_or(|(b, _)| d2 < b) {
            let ml = (s.m.x * s.m.x + s.m.y * s.m.y + s.m.z * s.m.z).sqrt().max(1e-12);
            let along = (dx * s.m.x + dy * s.m.y + dz * s.m.z).abs() / (d2.sqrt().max(1e-12) * ml);
            best = Some((d2, along >= 0.99 && s.m.z / ml <= WALL_MZ));
        }
    }
    best.is_some_and(|(_, wall)| wall)
}

/// Whether the hole `l` of a level's forbidden-center region, at center
/// height `cz`, has a wall or a chamfer under the ball at one of 16
/// sampled stations: the wall of a pocket or a cavity, the chamfer round
/// its mouth. A ball that only leans on a rim - a hole it cannot enter,
/// the lip of a pocket - finishes nothing, and gets no ring.
///
/// Open air is not asked here. The ladder column-trims a hole it keeps,
/// station by station: a center reached down a clear column came through
/// air and touches the surface from outside, and a buried wavefront has
/// no such station, so it is left with nothing and is discarded. A
/// sample of the stations asked first could only lose a ride: an
/// opening whose open part fell between the samples was dropped whole.
pub(super) fn on_a_wall(l: &Loop, cz: f64, sups: &SupSet) -> bool {
    let pts = l.points();
    pts.iter().step_by((pts.len() / 16).max(1)).any(|q| rests_on_a_wall(Point3::new(q.x, q.y, cz), sups))
}
