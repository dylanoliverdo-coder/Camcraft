//! #8870: the bore side's helix into a column that no level opened, with
//! its link to the lead-in. The rings above cut only their own band, so
//! where the helix cannot close on the lead-in's start, the link from the
//! orbit to it crosses core that stands to the top of the material. The
//! helix stops at each plane that the stock under the link asks for, cuts
//! the link there, comes back on that cut and goes on down.
//!
//! Provenance: our own stepdown law of #8397 (`contour_avoid_stock`) on the
//! descent of `contour_bore`; the input of issue #8870. No vendor material
//! consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::helix_closed;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::helix_turns;

use super::contour_arc_lane::stock_ceiling;
use super::contour_avoid_stock::{Opened, stock_planes};
use super::contour_bore::BoreStep;
use super::contour_entry::Engage;
use super::descent::{Lvl, dive_link};
use super::descent_pass_room::links_to;

impl BoreStep {
    /// Does this descent go down in a column that no level opened (#2004)?
    pub(super) fn new_column(&self, p: &super::contour::ContourParams) -> bool {
        !self.first && !self.opened && self.prev_z < p.clearance_z && self.tz > self.prev_z
    }
}

/// A placed helix: its start on the orbit, the center, the height it goes
/// down from, its turns and the height of one turn (0: two radii).
pub(super) struct Orbit {
    pub start: Point2,
    pub center: Point2,
    pub from: f64,
    pub turns: f64,
    pub pitch: f64,
}

/// Fly `o` down to the level of `s` and link it to the lead-in's start.
/// Returns the dive point when a link was cut, as [`dive_link`] does.
pub(super) fn helix_with_link(b: &mut PathBuilder, eng: &Engage, s: &BoreStep, lvl: &Lvl, o: &Orbit) -> Option<Point2> {
    let Engage { p, m, .. } = *eng;
    let a = &p.links.approach;
    let (e2, z) = (s.e2, s.z);
    let r = (o.start.x - o.center.x).hypot(o.start.y - o.center.y);
    let (fd, lf) = (a.descent_feed(p.feed), a.lead_feed(p.feed));
    let (mut from, mut turns) = (o.from, o.turns);
    let planes = if s.new_column(p) { link_planes(b, eng, s, lvl, o) } else { Vec::new() };
    let planes: Vec<f64> = planes.into_iter().filter(|&q| q < from && q > z).collect();
    if !planes.is_empty() {
        b.note_once(&format!(
            "entry: the link from the helix at ({:.3}, {:.3}) to the lead-in at ({:.3}, {:.3}) crosses stock that no level above cut - it is cut one stepdown at a time",
            o.start.x, o.start.y, e2.x, e2.y
        ));
    }
    for at in planes {
        // The whole descent has its turns, thus a part of it has them too.
        helix_closed(b, o.start, o.center, from, at, helix_turns(from - at, r, o.pitch).unwrap_or(o.turns), fd, !a.helix_cw);
        b.push(MoveKind::Feed, Point3::new(e2.x, e2.y, at), Some(lf));
        b.push(MoveKind::Feed, Point3::new(o.start.x, o.start.y, at), Some(lf));
        from = at;
        turns = helix_turns(from - z, r, o.pitch).unwrap_or(o.turns);
    }
    helix_closed(b, o.start, o.center, from, z, turns, fd, !a.helix_cw);
    dive_link(b, lvl, o.start, e2, z, m)
}

/// The planes over the level at which the link of `o` is cut first: none
/// where the helix closes on the lead-in's start, where the link is not
/// flown at depth, or where it meets no more than one stepdown of stock.
/// The stock is read after the helix, which opens the link's first part.
fn link_planes(b: &PathBuilder, eng: &Engage, s: &BoreStep, lvl: &Lvl, o: &Orbit) -> Vec<f64> {
    let (p, d) = (eng.p, o.start);
    if (d.x == s.e2.x && d.y == s.e2.y) || !links_to(lvl, d, s.e2) {
        return Vec::new();
    }
    let mut trial = b.clone();
    helix_closed(&mut trial, d, o.center, o.from, s.z, o.turns, p.feed, !p.links.approach.helix_cw);
    let mut opened = Opened::default();
    opened.read(trial.moves());
    let mut planes = stock_planes(&opened, stock_ceiling(p), p.stepdown, p.tool_diameter * 0.5, &[&[d, s.e2]], s.z);
    planes.pop();
    planes
}
