//! #8648: the rapids across beside the tabbed levels of a 2D Contour clear the
//! stock that the tabbed levels leave. A tabbed level drops its leads (#8369),
//! and a window between two tabs has none, so no level opened the way that such
//! a rapid takes.
//!
//! The emitters do not know this rule. They make the path, its "Do not touch"
//! links and their refusals first. Then [`TabLift::raise`] replaces a low
//! rapid across by up, across and down. The plane only rises, each other move
//! stays, and the feed after it starts where it did. The application plans its
//! links over the fixtures between the two steps: it asks for the path without
//! the lift (`Approach::tab_lift_held`) and raises the rapids last.
//!
//! Provenance: our own plane rule (lift over the stock, cross, come down);
//! general machining practice, no vendor material consulted.

use crate::approach::Approach;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

use super::contour_params::ContourParams;

/// The note of the rapids that the lift had to leave low.
pub const TAB_LIFT_LEFT: &str = "tabs: a rapid beside a tabbed level stays at its own plane - the tool would hit an item or a fixture there, or a fixture there cannot be read";

/// The planes of the lift for one 2D Contour with tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabLift {
    /// A level under this plane is a tabbed one.
    tab_top: f64,
    /// The retract plane, under clearance.
    hop: f64,
    /// The plane of the raised rapids.
    plane: f64,
    /// The top of the stock that can stand here: a rapid down stops on it.
    stock: f64,
    /// The slower one of the plunge feed and the feed of the entry.
    plunge_feed: f64,
    /// So many cuts, from the first one, are of closed loops. A run after them
    /// has no tab.
    ring_cuts: usize,
}

impl TabLift {
    /// `None` without tabs, or where a height is not a number.
    #[must_use]
    pub fn new((clearance, retract): (f64, f64), (top, bottom): (f64, f64), (tabs, tab_height): (u32, f64), plunge_feed: f64, ap: &Approach) -> Option<Self> {
        let entry = ap.entry_top(top);
        let height = if ap.plunge_height.is_finite() { ap.plunge_height.max(0.0) } else { 0.0 };
        let stated = ap.feed_start.rapid_stop(height, entry, clearance).ok().flatten().filter(|z| z.is_finite());
        // Also the stock that is not stated as the material's top: it can stand
        // here. To cross higher, and to feed down to it, is never wrong. So the
        // read over the whole box counts too (#7370): a rapid across leaves the
        // sweep of the cuts, and stock can stand between them.
        let stock = [ap.stock_top, ap.stay_down_top, ap.tab_lift_held.and_then(|(_, top)| top)].into_iter().flatten().filter(|s| s.is_finite()).fold(entry, f64::max);
        let lift = Self {
            tab_top: bottom + tab_height,
            hop: retract.min(clearance),
            plane: stated.map_or(stock + height, |z| z.max(stock + height)).min(clearance),
            stock,
            plunge_feed: ap.plunge(plunge_feed).min(plunge_feed),
            ring_cuts: usize::MAX,
        };
        (tabs > 0 && [lift.tab_top, lift.hop, lift.plane, lift.stock].iter().all(|z| z.is_finite())).then_some(lift)
    }

    /// The lift of a path with open runs after its first `cuts` moves that are no
    /// rapid.
    #[must_use]
    pub fn with_ring_cuts(self, cuts: usize) -> Self {
        Self { ring_cuts: cuts, ..self }
    }

    /// The plane of the raised rapids.
    #[must_use]
    pub fn plane(&self) -> f64 {
        self.plane
    }

    /// `None` also where the caller raises the rapids itself.
    pub(super) fn of(p: &ContourParams) -> Option<Self> {
        let a = &p.links.approach;
        Self::new((p.clearance_z, p.retract_z), (p.top_z, p.bottom_z), (p.tab_count, p.tab_height), p.plunge_feed, a).filter(|_| a.tab_lift_held.is_none())
    }

    /// Raise each rapid across that comes from a tabbed level or goes to one.
    /// `bad` judges the rapid, and then the moves in its place: where the tool
    /// hits something, the rapid stays and a note says so. Returns how many rose.
    pub fn raise(&self, path: &mut Toolpath, bad: impl Fn(&[Move]) -> bool) -> usize {
        let mut swaps = Vec::new();
        let mut left = false;
        for i in self.beside(path) {
            let Some((m, legs)) = path.moves.get(i).and_then(|m| Some((*m, self.legs(m)?))) else { continue };
            if bad(&[m]) || bad(&legs) {
                left = true;
            } else {
                swaps.push((i, legs));
            }
        }
        let raised = swaps.len();
        splice(path, swaps);
        if left && !path.notes.iter().any(|n| n == TAB_LIFT_LEFT) {
            path.notes.push(TAB_LIFT_LEFT.into());
        }
        raised
    }

    /// The rapids across with a cut of a closed loop under the top of the tabs
    /// between them and the rapid across before or after them.
    fn beside(&self, path: &Toolpath) -> Vec<usize> {
        let cross: Vec<usize> = path.moves.iter().enumerate().filter(|(_, m)| across(m)).map(|(i, _)| i).collect();
        let rings = path.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid).nth(self.ring_cuts).map_or(path.moves.len(), |(i, _)| i);
        // Is there a cut under the tabs in these moves? `None`: no cut at all.
        // A link of more than one rapid across reads the cuts at its two ends.
        let tabbed = |from: usize, to: usize| {
            let cuts = path.moves.get(from..to).unwrap_or_default().iter().zip(from..).filter(|(m, _)| m.kind != MoveKind::Rapid);
            cuts.fold(None, |any, (m, i)| Some(any == Some(true) || i < rings && m.from.z.min(m.to.z) < self.tab_top))
        };
        let starts = std::iter::once(0).chain(cross.iter().map(|i| i + 1));
        let ends = cross.iter().copied().chain([path.moves.len()]);
        let gaps: Vec<Option<bool>> = starts.zip(ends).map(|(a, b)| tabbed(a, b)).collect();
        let beside = |k: usize| {
            let (before, after) = gaps.split_at((k + 1).min(gaps.len()));
            before.iter().rev().find_map(|g| *g) == Some(true) || after.iter().find_map(|g| *g) == Some(true)
        };
        cross.iter().enumerate().filter(|&(k, _)| beside(k)).map(|(_, &i)| i).collect()
    }

    /// Up, across and down in the place of `m`. `None` where `m` is not lower
    /// than the plane. Also `None` under the retract plane: the one rapid across
    /// there is the low hop over a tab, which the cuts of the levels above
    /// cleared (#3685, `contour_tab_hop`).
    fn legs(&self, m: &Move) -> Option<Vec<Move>> {
        let z = m.from.z;
        if z >= self.plane || z < self.hop {
            return None;
        }
        let (up, over) = (Point3::new(m.from.x, m.from.y, self.plane), Point3::new(m.to.x, m.to.y, self.plane));
        let mut legs = vec![Move { to: up, ..*m }, Move { from: up, to: over, ..*m }];
        // Never a rapid down into the stock: the rest is a feed.
        let stop = Point3::new(m.to.x, m.to.y, self.stock.clamp(z, self.plane));
        if stop.z < self.plane {
            legs.push(Move { from: over, to: stop, ..*m });
        }
        if stop.z > z {
            legs.push(Move { from: stop, to: m.to, kind: MoveKind::Plunge, feed: Some(self.plunge_feed), ..*m });
        }
        Some(legs)
    }
}

/// A straight, flat rapid that moves in XY.
fn across(m: &Move) -> bool {
    m.kind == MoveKind::Rapid && m.arc.is_none() && m.from.z == m.to.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
}

/// Replace each of these moves by its new ones and move the indices of the spans
/// that the control compensates. No span holds a rapid across.
fn splice(path: &mut Toolpath, swaps: Vec<(usize, Vec<Move>)>) {
    let moved = |i: usize| swaps.iter().filter(|(at, _)| *at < i).fold(i, |i, (_, new)| i + new.len() - 1);
    for c in &mut path.comps {
        (c.first, c.last) = (moved(c.first), moved(c.last));
    }
    let old = std::mem::take(&mut path.moves);
    let mut swaps = swaps.into_iter().peekable();
    for (i, m) in old.into_iter().enumerate() {
        match swaps.next_if(|(at, _)| *at == i) {
            Some((_, new)) => path.moves.extend(new),
            None => path.moves.push(m),
        }
    }
}

#[cfg(test)]
#[path = "tab_lift_tests.rs"]
mod tests;
