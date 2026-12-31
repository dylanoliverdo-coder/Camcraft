//! Which places of a page were lost, each kind with a note of its own; and the
//! points of an operation by their kind.
//! Provenance: our own page law.

use super::draft::{PagePlaces, take_holes};
use super::holes::other_axes;
use crate::geo2d::Point2;
use crate::operation::OpParams;

/// Which pending places a page lost: holes, start, exit, tabs and other points.
/// Each one has a review note of its own, and only a new place of the same kind
/// answers it: an exit is no answer to a lost start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lost(pub(super) [bool; 5]);

impl Lost {
    pub const NOTES: [&'static str; 5] = [
        "the holes that you chose on the page do not lie on the part any more and were dropped: pick them again, or check the stored ones and confirm the review",
        "the start point that you picked on the page does not lie on the part any more and was dropped: pick it again, or check the start and confirm the review",
        "the exit point that you picked on the page does not lie on the part any more and was dropped: pick it again, or check the exit and confirm the review",
        "the tabs that you gave on the page do not lie on the part any more and were dropped: give them again, or check them and confirm the review",
        "the points that you gave on the page do not lie on the part any more and were dropped: give them again, or check them and confirm the review",
    ];

    /// The kinds of places that `mine` has in another way than `base`, with what
    /// stands beside the place in its record.
    #[must_use]
    pub fn between(base: &OpParams, mine: &OpParams) -> Self {
        let (x, y) = (base.path_picks(), mine.path_picks());
        let mut rest = mine.clone();
        take_holes(&mut rest, base);
        let holes = rest != *mine;
        if let Some(picks) = rest.path_picks_mut() {
            (picks.start, picks.exit) = (x.start.clone(), x.exit.clone());
        }
        let rest = PagePlaces::pending(base, &rest);
        let ([.., a, b], [.., c, d]) = (other(base, mine), other(mine, base));
        let (tabs, points) = (a || c, b || d);
        Self([holes, x.start != y.start, x.exit != y.exit, rest && tabs, rest && (points || !tabs)])
    }

    /// The kinds that `mine` gives anew: an answer to a lost one. A feed beside a
    /// point, a depth and another order are none.
    #[must_use]
    pub fn again(base: &OpParams, mine: &OpParams) -> Self {
        let [start, exit, tabs, points] = other(base, mine);
        Self([other_axes(base, mine), start, exit, tabs, points])
    }

    #[must_use]
    pub fn any(self) -> bool {
        self.0.contains(&true)
    }

    /// These, and the ones of `more`.
    #[must_use]
    pub fn and(self, more: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] || more.0[i]))
    }

    /// Without the ones that were given again.
    #[must_use]
    pub fn without(self, again: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] && !again.0[i]))
    }

    pub(super) fn notes(self) -> impl Iterator<Item = &'static str> {
        Self::NOTES.into_iter().zip(self.0).filter_map(|(note, lost)| lost.then_some(note))
    }
}

/// Whether the list has a point there.
pub(super) fn has(all: &[Point2], p: Point2) -> bool {
    all.iter().any(|q| (q.x - p.x).hypot(q.y - p.y) <= 1e-6)
}

/// The kinds of [`marks`] with a point in `mine` that `base` does not have. Where
/// the places are no points, each change counts as one.
fn other(base: &OpParams, mine: &OpParams) -> [bool; 4] {
    let (Some(a), Some(b)) = (marks(base), marks(mine)) else {
        let (x, y) = (base.path_picks(), mine.path_picks());
        return [x.start != y.start, x.exit != y.exit, x.tabs != y.tabs, PagePlaces::pending(base, mine)];
    };
    std::array::from_fn(|k| b[k].iter().any(|p| !has(&a[k], *p)))
}

/// All of [`marks`].
pub(super) fn points(p: &OpParams) -> Option<Vec<Point2>> {
    marks(p).map(|all| all.concat())
}

/// The start points, the exit points, the tabs and the other points that lie on an
/// outline or beside one. `None`: a place that is no point of the upright plane.
pub(super) fn marks(p: &OpParams) -> Option<[Vec<Point2>; 4]> {
    let picks = p.path_picks();
    let xy = |all: &[crate::path_picks::PathPick]| all.iter().map(|pick| pick.xy).collect::<Vec<_>>();
    let (mut at, mut tabs) = (Vec::new(), xy(&picks.tabs));
    let mut add = |more: &[[f64; 2]]| at.extend(more.iter().map(|p| Point2::new(p[0], p[1])));
    let mut tab = |more: &[[f64; 2]]| tabs.extend(more.iter().map(|p| Point2::new(p[0], p[1])));
    let sheet = match p {
        OpParams::Circular { center, .. } => {
            add(&[[center.x, center.y]]);
            None
        }
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => {
            add(&[[a.x, a.y], [b.x, b.y]]);
            None
        }
        OpParams::SlotUndercut(s) => {
            add(&[[s.a.x, s.a.y], [s.b.x, s.b.y]]);
            None
        }
        OpParams::Trace { edge: Some(e), .. } => {
            add(e.keep.as_ref().map_or(&[], |k| k.as_slice()));
            None
        }
        OpParams::WireContour(w) => {
            tab(w.tabs.as_ref().map_or(&[], |t| t.at.as_slice()));
            let pairs = w.four_axis.iter().flat_map(|f| &f.sync).flat_map(|s| [s.upper, s.lower]).flatten();
            add(&pairs.collect::<Vec<_>>());
            None
        }
        OpParams::PlasmaProfile(o) => Some((&o.tabs, &o.rules.actions)),
        OpParams::LaserProfile(o) => Some((&o.tabs, &o.rules.actions)),
        OpParams::WaterjetProfile(o) => Some((&o.tabs, &o.rules.actions)),
        OpParams::Probe { .. } | OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_) | OpParams::RotaryGuided { axial_window: Some(_), .. } => return None,
        OpParams::Pocket { corner_relief, .. } | OpParams::Offset2D { corner_relief, .. } | OpParams::Adaptive2D { corner_relief, .. }
            if !corner_relief.overrides.is_empty() => return None,
        _ => None,
    };
    if let Some((tabs, actions)) = sheet {
        add(&actions.iter().map(|a| [a.at.x, a.at.y]).collect::<Vec<_>>());
        if let Some(t) = tabs {
            tab(&t.at);
            tab(&t.suppress);
            tab(&t.overrides.iter().map(|o| o.near).collect::<Vec<_>>());
        }
    }
    let typed = p.links().is_some_and(|l| l.approach.typed_hole.is_some());
    (p.tilt().is_none() && !typed).then(|| [xy(&picks.start), xy(&picks.exit), tabs, at])
}
