//! Metal that can stand between the grid lines of a body where two upright walls of its
//! cuts meet or stand close together: a post, a tooth, a rib (#9670).
//!
//! A cut leaves an upright wall from its edge up ([`Wall::edge`]): for a flat end mill
//! from its floor, for a ball from the height where it is almost as wide as its tool. So
//! metal thinner than a cell stands at a crossing of two walls only where no other cut
//! goes under the higher of the two edges there. The passes of a finish cover the
//! crossings of each other, so they give nothing here, whatever their number.
//!
//! The crossings are found cell by cell. A cell that a cut covers is done at once. At a
//! crossing that is left, the air of the cuts says how high the metal stands. No ray is
//! read for them; only the blank, the clips and the cuts from another direction are read,
//! along the line of the metal.
//!
//! **The limit is on the safe side.** After [`PAIRS`] pairs of walls, a cell with walls
//! that no cut covers is not searched. All that its cuts can leave counts as metal
//! ([`Feature::unread`]), and so does a line that cannot be read.
//!
//! Provenance: elementary plane geometry of lines and circles over the simulation's own
//! `History` cuts; a uniform grid as the broad phase.

use std::collections::HashMap;

use super::carry::Body;
use super::carry_cut::Cut;
use super::carry_exact::Frame;
use super::carry_history::{History, Span};
use super::dexel_arc::ArcSweep;
use super::side_cap::lift;
use super::side_cross_geom::{Wall, blank_walls, crossings, same_frame, walls_of};
use super::side_feature_near::{Blocks, Done};
use crate::geometry::Point3;

/// The most pairs of walls that one direction compares.
pub(super) const PAIRS: usize = 20_000_000;
/// The most cells of the broad phase.
const CELLS: f64 = 16_384.0;
/// How far beside a crossing the metal is looked for, mm: a tooth is wider than that.
pub(super) const BESIDE: [f64; 2] = [0.005, 0.02];
/// The directions that are looked in there.
const AROUND: u32 = 32;
/// More than the rounding of a distance, mm, for all that stands within 1e9 mm of the origin.
pub(super) const ROUNDING: f64 = 1e-6;

#[cfg(test)]
#[path = "side_feature_tests.rs"]
mod tests;

#[cfg(test)]
thread_local! {
    /// How many floors were read ([`Group::over`]).
    pub(super) static FLOORS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Ask all cuts everywhere, as before #10188: for the tests that compare the two.
    static ASK_ALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Can a cut be left out where it cannot change the answer? Only a test says no.
#[cfg(test)]
pub(super) fn leaves_out() -> bool {
    !ASK_ALL.with(std::cell::Cell::get)
}
#[cfg(not(test))]
pub(super) const fn leaves_out() -> bool {
    true
}

/// A line of metal along the axis of the cuts that made it.
#[derive(Clone, Debug)]
pub(super) struct Feature {
    /// From the frame of those cuts to the reader.
    pub(super) frame: Frame,
    x: f64,
    y: f64,
    spans: Vec<Span>,
    /// Not known to be metal: the search did not come to it.
    pub(super) unread: bool,
}

impl Feature {
    /// The two ends of each piece of metal, in the frame of the reader.
    pub(super) fn ends(&self) -> impl Iterator<Item = (Point3, Point3)> + '_ {
        let at = |z| self.frame.apply(Point3::new(self.x, self.y, z));
        self.spans.iter().map(move |s| (at(s.0), at(s.1)))
    }
}

/// The cuts of one direction, in their own frame.
pub(super) struct Group {
    frame: Frame,
    /// Those cuts alone, for the index of their reach.
    pub(super) own: History,
    sweeps: Vec<Option<ArcSweep>>,
    /// The blank, the clips and the cuts from each other direction.
    others: History,
}

impl Group {
    /// The cuts of `h` by their direction. An arc has one cut for each of its pieces, and
    /// each piece has the whole arc.
    fn all(h: &History) -> Vec<Self> {
        let mut found: Vec<(Frame, Vec<Cut>)> = Vec::new();
        for cut in &h.cuts {
            let own = Cut { frame: Frame::IDENTITY, ..cut.clone() };
            match found.iter_mut().find(|(f, _)| same_frame(*f, cut.frame)) {
                Some((_, cuts)) => {
                    if !cuts.last().is_some_and(|c| std::sync::Arc::ptr_eq(&c.profile, &own.profile)) {
                        cuts.push(own);
                    }
                }
                None => found.push((cut.frame, vec![own])),
            }
        }
        let bare = History { cuts: Vec::new(), entry: None, ..h.clone() };
        found
            .into_iter()
            .map(|(frame, cuts)| {
                let q = frame.q;
                let back = Frame { q: [0, 1, 2].map(|i| [0, 1, 2].map(|j| q[j][i])), t: frame.back(Point3::ZERO) };
                let mut others = bare.clone();
                others.cuts = h.cuts.iter().filter(|c| !same_frame(c.frame, frame)).cloned().collect();
                let others = others.turned(back);
                let sweeps = cuts.iter().map(|c| c.profile.motion.arc.filter(|a| a.plane.is_xy()).and_then(|a| ArcSweep::of(&c.profile.motion, a))).collect();
                Self { frame, own: History { cuts, ..bare.clone() }, sweeps, others }
            })
            .collect()
    }

    /// No metal stands over this height within `near` of the place, for the cut `i`. A negative
    /// `near`: the least height that the cut can have at a place that is so far from this one.
    pub(super) fn over(&self, i: usize, (x, y): (f64, f64), near: f64) -> f64 {
        #[cfg(test)]
        FLOORS.with(|n| n.set(n.get() + 1));
        let (Some(cut), Some(sweep)) = (self.own.cuts.get(i), self.sweeps.get(i)) else { return f64::INFINITY };
        let m = &cut.profile.motion;
        let tool = match sweep {
            // No place of an arc is closer than its circle, and to read the circle takes no
            // angle (#10188). Most arcs of an adaptive end here.
            Some(s) if leaves_out() && ((x - s.ox).hypot(y - s.oy) - s.rad).abs() + near > cut.profile.radius + ROUNDING => return f64::INFINITY,
            Some(sweep) => sweep.nearest(x, y),
            None if m.arc.is_some_and(|a| !a.plane.is_xy()) => return f64::INFINITY,
            None => {
                let (dx, dy, dz) = (m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z);
                let long = dx * dx + dy * dy;
                // Straight down: the lowest place.
                let t = if long > 0.0 { (((x - m.from.x) * dx + (y - m.from.y) * dy) / long).clamp(0.0, 1.0) } else { f64::from(u8::from(dz < 0.0)) };
                Point3::new(m.from.x + dx * t, m.from.y + dy * t, m.from.z + dz * t)
            }
        };
        let air = tool.z + lift(&cut.profile, ((x - tool.x).hypot(y - tool.y) + near).max(0.0));
        if air.is_nan() { f64::INFINITY } else { air }
    }

    /// The lowest [`Group::over`] of the cuts `ids`; it can stop at `enough`. A cut that ends
    /// the search goes to the front: it mostly takes the next place too. The order of `ids`
    /// does not change an answer that is over `enough`: that is the lowest of them all.
    fn air(&self, ids: &mut [usize], at: (f64, f64), near: f64, enough: f64) -> f64 {
        let mut air = f64::INFINITY;
        for k in 0..ids.len() {
            air = air.min(self.over(ids[k], at, near));
            if air <= enough {
                ids.swap(0, k);
                break;
            }
        }
        air
    }

    /// The cuts of `ids` that can take metal within `far` of the place (#10188).
    ///
    /// No other cut can: [`Group::over`] is infinite where the path of the tool is further off
    /// than its radius. The distance to a path changes by no more than the step between two
    /// places. So a cut whose path is further than its radius and `far` from here is further
    /// than its radius from each place within `far`.
    fn reaching(&self, mut ids: Vec<usize>, at: (f64, f64), far: f64) -> Vec<usize> {
        ids.retain(|&i| !leaves_out() || self.over(i, at, -far).is_finite());
        ids
    }

    /// Does one cut take all metal over `edge` at each place that [`Group::beside`] reads round
    /// a crossing, and at the crossing (#10188)? Then there is nothing to read there.
    ///
    /// Only a tool on one level is asked. Its height is the same at each place of its path, and
    /// [`lift`] never falls with the distance from the axis. A place within `d` of the crossing
    /// is at most `d` further from the path, so the cut stands no higher there than [`Group::over`]
    /// says with `near = d`. On a slope the nearest place of the path has another height.
    fn taken(&self, ids: &mut [usize], at: (f64, f64), edge: f64) -> bool {
        let level = |i: usize| self.own.cuts.get(i).is_some_and(|c| c.profile.motion.from.z == c.profile.motion.to.z);
        let by = ids.iter().position(|&i| leaves_out() && level(i) && self.over(i, at, BESIDE[1] + ROUNDING) <= edge);
        if let Some(k) = by {
            ids.swap(0, k);
        }
        by.is_some()
    }

    /// The metal on the line at a place, under the air of the cuts. A line that cannot be
    /// read counts as metal between the ends of the blank.
    fn metal(&self, (x, y): (f64, f64), air: f64, (z0, z1): Span) -> Vec<Span> {
        let spans = self.others.spans(x, y).unwrap_or_else(|_| vec![(z0, z1)]);
        spans.into_iter().map(|s| (s.0, s.1.min(air))).filter(|s| s.1 - s.0 > Body::FILM).collect()
    }

    /// The metal beside a crossing of two walls. The crossing itself is on the skin of two
    /// cuts, and cuts that end on one line leave nothing there.
    fn beside(&self, ids: &[usize], (x, y): (f64, f64), edge: f64) -> Option<((f64, f64), f64)> {
        // The same few cuts answer for all these places.
        let mut close = self.reaching(ids.to_vec(), (x, y), BESIDE[1] + ROUNDING);
        let places = BESIDE.iter().flat_map(|r| {
            (0..AROUND).map(move |k| {
                let turn = std::f64::consts::TAU * f64::from(k) / f64::from(AROUND);
                (x + r * turn.cos(), y + r * turn.sin())
            })
        });
        places.map(|at| (at, self.air(&mut close, at, 0.0, edge))).filter(|p| p.1 > edge).max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// The broad phase over the blank, in the frame of one direction.
pub(super) struct Cells {
    pub(super) from: (f64, f64),
    pub(super) side: f64,
    pub(super) n: (usize, usize),
    walls: Vec<Vec<usize>>,
}

impl Cells {
    /// Each wall in the cells that it comes near to. `None` for a blank with no size.
    fn of(walls: &[Wall], (lo, hi): (Point3, Point3), gap: f64) -> Option<Self> {
        let (w, h) = (hi.x - lo.x, hi.y - lo.y);
        let side = (2.0 * gap).max((w * h / CELLS).sqrt()).max(w.max(h) / CELLS);
        if !(side.is_finite() && side > 0.0 && w > 0.0 && h > 0.0) {
            return None;
        }
        let n = ((w / side).ceil().max(1.0) as usize, (h / side).ceil().max(1.0) as usize);
        let mut out = Self { from: (lo.x, lo.y), side, n, walls: vec![Vec::new(); n.0 * n.1] };
        let near = side * std::f64::consts::FRAC_1_SQRT_2 + 0.5 * gap;
        for (i, wall) in walls.iter().enumerate() {
            let b = wall.bound.bbox();
            let span = |a: f64, b: f64, from: f64, n: usize| {
                let (first, last) = (((a - 0.5 * gap - from) / side).floor().max(0.0), ((b + 0.5 * gap - from) / side).floor());
                (first as usize)..if last < 0.0 { 0 } else { (last as usize).saturating_add(1).min(n) }
            };
            for iy in span(b[2], b[3], lo.y, n.1) {
                for ix in span(b[0], b[1], lo.x, n.0) {
                    let (x, y) = out.middle(ix + iy * n.0);
                    if wall.bound.distance(x, y) <= near {
                        out.walls[ix + iy * n.0].push(i);
                    }
                }
            }
        }
        Some(out)
    }

    fn middle(&self, k: usize) -> (f64, f64) {
        (self.from.0 + ((k % self.n.0) as f64 + 0.5) * self.side, self.from.1 + ((k / self.n.0) as f64 + 0.5) * self.side)
    }

    /// The cell as `[x0, x1, y0, y1]`.
    fn area(&self, k: usize) -> [f64; 4] {
        let ((x, y), half) = (self.middle(k), 0.5 * self.side);
        [x - half, x + half, y - half, y + half]
    }
}

/// The lines of metal between two walls of `h` that are closer together than `gap`, or
/// that cross. `most`: see [`PAIRS`].
pub(super) fn features(h: &History, gap: f64, most: usize) -> Vec<Feature> {
    let mut out = Vec::new();
    if !h.record || h.cuts.is_empty() || !(gap.is_finite() && gap > 0.0) {
        return out;
    }
    for group in Group::all(h) {
        group.search(gap, most, &mut out);
    }
    out
}

impl Group {
    fn search(&self, gap: f64, most: usize, out: &mut Vec<Feature>) {
        let blank = self.others.bounds();
        if !(blank.0.is_finite() && blank.1.is_finite()) {
            return;
        }
        let height = (blank.0.z, blank.1.z);
        // Each level of a pocket gives the same wall again: the deepest one holds.
        let mut deepest: HashMap<[i64; 7], Wall> = HashMap::new();
        for wall in walls_of(&self.own.cuts, gap) {
            deepest.entry(wall.key()).and_modify(|w| if wall.edge < w.edge { *w = wall }).or_insert(wall);
        }
        let mut walls: Vec<Wall> = deepest.into_values().filter(|w| w.edge < height.1).collect();
        // A skin between a cut and the side of the blank is thin metal too (#9887).
        walls.extend(blank_walls(&self.others));
        // The map has no order of its own.
        walls.sort_by(|a, b| a.cut.cmp(&b.cut).then_with(|| a.key().cmp(&b.key())));
        let Some(cells) = Cells::of(&walls, blank, gap) else { return };
        let (mut pairs, mut blocks) = (0_usize, Blocks::default());
        for (k, near) in cells.walls.iter().enumerate().filter(|(_, w)| w.len() > 1) {
            let area = cells.area(k);
            let half = cells.side * std::f64::consts::FRAC_1_SQRT_2;
            let mut ids = self.own.region_cut_ids(area[0], area[1], area[2], area[3]);
            let block = blocks.of(self, &cells, k);
            ids.retain(|&i| block.get(i).is_none_or(|near| *near));
            let mut ids = self.reaching(ids, cells.middle(k), half + BESIDE[1] + ROUNDING);
            let lowest = near.iter().filter_map(|&i| walls.get(i)).map(|w| w.edge).fold(f64::INFINITY, f64::min);
            let air = self.air(&mut ids, cells.middle(k), half, lowest);
            let seen: Vec<Wall> = near.iter().filter_map(|&i| walls.get(i)).filter(|w| w.edge < air).copied().collect();
            if seen.len() < 2 {
                continue;
            }
            pairs = pairs.saturating_add(seen.len() * (seen.len() - 1) / 2);
            if pairs > most {
                self.unread(area, gap, air, height, out);
                continue;
            }
            self.pairs(&seen, area, gap, &mut ids, height, out);
        }
    }

    /// The features of one cell.
    fn pairs(&self, seen: &[Wall], area: [f64; 4], gap: f64, ids: &mut [usize], height: Span, out: &mut Vec<Feature>) {
        let mut done = Done::default();
        let mut places = Vec::new();
        for (i, a) in seen.iter().enumerate() {
            for b in seen.iter().skip(i + 1).filter(|b| b.cut != a.cut) {
                places.clear();
                crossings(a, b, gap, area, &mut places);
                let edge = a.edge.max(b.edge);
                for &(at, between) in &places {
                    if self.taken(ids, at, edge) || done.has(at) {
                        continue;
                    }
                    let stands = if between { Some((at, self.air(ids, at, 0.0, edge))).filter(|s| s.1 > edge) } else { self.beside(ids, at, edge) };
                    let Some((place, air)) = stands else { continue };
                    let spans = self.metal(place, air, height);
                    if spans.last().is_some_and(|s| s.1 > edge) {
                        done.push(at);
                        out.push(Feature { frame: self.frame, x: place.0, y: place.1, spans, unread: false });
                    }
                }
            }
        }
    }

    /// All that the cuts can leave in a cell that is not searched.
    fn unread(&self, [x0, x1, y0, y1]: [f64; 4], gap: f64, air: f64, height: Span, out: &mut Vec<Feature>) {
        let n = ((x1 - x0) / gap).ceil().clamp(1.0, 1e3) as u32;
        let at = |from: f64, to: f64, i: u32| from + (to - from) * (f64::from(i) + 0.5) / f64::from(n);
        for (x, y) in (0..n * n).map(|k| (at(x0, x1, k % n), at(y0, y1, k / n))) {
            let spans = self.metal((x, y), air, height);
            if !spans.is_empty() {
                out.push(Feature { frame: self.frame, x, y, spans, unread: true });
            }
        }
    }
}
