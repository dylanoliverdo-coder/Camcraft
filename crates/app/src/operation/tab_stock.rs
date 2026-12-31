//! #5611: a 2D Contour tab is as thick in the stock as the Tab height
//! says. The contour kernel carries its tabs below `bottom_z +
//! tab_height` (#2579). Where Bottom Z stands under the stock's bottom -
//! a cut through a sheet into a spoil board - that sum took the
//! break-through out of the tab: Bottom Z 1 mm under the stock and a
//! 1.5 mm tab left 0.5 mm of tab in the stock, and nothing said so. A
//! thin tab can break, and the part then moves into the cutter. There
//! the height counts from the stock's bottom, and the path says so.
//!
//! Both notes are the path's, not the parameters': only a closed loop cut
//! under the tab top carries tabs, or one the kernel holds whole there
//! (its tabs fill the loop, or no bridge fits). A path with neither cuts
//! none whatever the Tab count, and says that instead - a note of tabs on
//! it would name a hold that is not there. That is a path of open runs
//! alone (an open boundary, a pick of open runs), a pick whose closed
//! loops were all skipped as blocked, or a picked ring of a part that
//! stops on its own floor above the tab top (#5653 review).
//!
//! Provenance: the shop practice that a holding tab is measured in the
//! sheet it holds; our own rule. No vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::links::Links;
use crate::machining2d::{ContourParams, TABS_HELD_NOTE, TabLift};
use crate::units::{self, Unit};

use super::OpParams;
use super::heights::ResolvedHeights;

/// Under this the two bottoms are one plane (the document generation
/// tolerance at the stock boundary).
const Z_TOL: f64 = 1e-6;

/// How far `bottom_z` stands under the stock's bottom on a contour that
/// carries tabs: what the kernel's tab height gains, so that a tab's top
/// stands `tab_height` over the stock's bottom. Zero where there are no
/// tabs, where Bottom Z is at or above the stock's bottom, and where the
/// stock's bottom is not known (`None`: no stock, or a tilted frame the
/// stock box does not read in) - there the height counts from Bottom Z,
/// as it always has.
pub(super) fn under(tab_count: u32, tab_height: f64, bottom_z: f64, stock_bottom: Option<f64>) -> f64 {
    let Some(stock_bottom) = stock_bottom else { return 0.0 };
    let gap = stock_bottom - bottom_z;
    if tab_count > 0 && tab_height > 0.0 && gap.is_finite() && gap > Z_TOL { gap } else { 0.0 }
}

/// #8648: only a 2D Contour with tabs asks for its path without the lift
/// (`Approach::tab_lift_held`, no cut of a closed loop yet). Each other kind
/// keeps its links as they are.
pub(super) fn held(params: &OpParams) -> Option<(usize, Option<f64>)> {
    matches!(params, OpParams::Contour { tab_count, .. } if *tab_count > 0).then_some((0, None))
}

/// [`held`] for `path` when `turn` turned it (a turned work offset): an arc in a
/// vertical plane becomes chords there, thus the closed loops have more cuts.
pub(super) fn held_turned(held: Option<(usize, Option<f64>)>, path: &Toolpath, turn: impl Fn(&Toolpath) -> Toolpath) -> Option<(usize, Option<f64>)> {
    let (cuts, top) = held?;
    let cut = |m: &Move| m.kind != MoveKind::Rapid;
    let last = path.moves.iter().enumerate().filter(|(_, m)| cut(m)).take(cuts).last();
    let loops = Toolpath::new(path.moves.iter().take(last.map_or(0, |(i, _)| i + 1)).copied().collect());
    Some((turn(&loops).moves.iter().filter(|m| cut(m)).count(), top))
}

/// The lift of the rapids beside the tabbed levels of a 2D Contour (#8648), from
/// the heights and the links of its last plan. `None` where the path cuts no tab.
/// `stock`: the box of the stock, in the frame of the heights.
pub(super) fn lift_of(params: &OpParams, hl: &ResolvedHeights, lk: &Links, stock: Option<(Point3, Point3)>) -> Option<TabLift> {
    let OpParams::Contour { tab_count, tab_height, plunge_feed, .. } = params else { return None };
    let (cuts, _) = lk.approach.tab_lift_held.filter(|&(cuts, _)| cuts > 0)?;
    let (top, bottom) = (hl.top?, hl.bottom?);
    let height = tab_height + under(*tab_count, *tab_height, bottom, stock.map(|(lo, _)| lo.z));
    TabLift::new((hl.clearance, hl.retract?), (top, bottom), (*tab_count, height), *plunge_feed, &lk.approach).map(|lift| lift.with_ring_cuts(cuts))
}

/// The note a contour carries where [`under`] raised its tabs: both
/// bottoms and the tab's top, so the operator reads the tab he gets.
pub(super) fn note(under: f64, tab_height: f64, bottom_z: f64, unit: Unit) -> Option<String> {
    (under > 0.0).then(|| {
        let len = |v: f64| format!("{} {}", units::len(v, unit, 3), unit.suffix());
        format!(
            "tabs: Bottom Z is {} under the stock bottom, so the Tab height {} counts from the stock bottom (Z{}): each tab's top is at Z{}",
            len(under),
            len(tab_height),
            units::len(bottom_z + under, unit, 3),
            units::len(bottom_z + under + tab_height, unit, 3)
        )
    })
}

/// `None` where `path` carries no tab. Else `Some(n)`: a cut along a level the contour kernel
/// tabs, under `bottom_z + tab_height` (its `is_tabbed`; `cp` carries the
/// height [`under`] raised), or a loop the kernel holds whole at those
/// levels ([`TABS_HELD_NOTE`]); `n` is how many cuts the path has. `n` is 0 where the loops
/// that it holds whole are all that it has: the lift (#8648) then has no cut of a closed
/// loop, and the first cut of an open run that joins the path is not one (#9462). Read on a
/// contour's closed loops alone, before any open run joins them.
pub(super) fn cuts_tabs(path: &Toolpath, cp: &ContourParams) -> Option<usize> {
    let top = cp.bottom_z + cp.tab_height;
    let tabs = cp.tab_count > 0
        && (path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.from.z.max(m.to.z) < top - Z_TOL)
            || path.notes.iter().any(|n| n.ends_with(TABS_HELD_NOTE)));
    tabs.then(|| path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).count())
}

/// The note of a contour that was asked for tabs and cuts none: no closed
/// loop of its path is cut under the tab top, and an open run carries no
/// tabs.
pub(super) fn none_cut(tab_count: u32, tab_height: f64) -> Option<String> {
    (tab_count > 0 && tab_height > 0.0).then(|| {
        format!("tabs: none are cut - no closed loop of this path is cut under the tab top, and an open run carries no tabs; the Tab count {tab_count} holds nothing here")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_gains_the_break_through_only_under_a_known_stock_bottom() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(near(under(4, 1.5, -1.0, Some(0.0)), 1.0), "1 mm under the stock");
        assert!(near(under(4, 1.5, 0.0, Some(0.0)), 0.0), "at the stock's bottom");
        assert!(near(under(4, 1.5, 2.0, Some(0.0)), 0.0), "above the stock's bottom");
        assert!(near(under(0, 1.5, -1.0, Some(0.0)), 0.0), "no tabs");
        assert!(near(under(4, 0.0, -1.0, Some(0.0)), 0.0), "no tab height");
        assert!(near(under(4, 1.5, -1.0, None), 0.0), "no stock, or a tilted frame");
        assert!(near(under(4, 1.5, f64::NAN, Some(0.0)), 0.0), "a Bottom Z that is not a number");
    }

    #[test]
    fn the_note_names_both_bottoms_and_the_tab_top() {
        let n = note(1.0, 1.5, -1.0, Unit::Millimeters).expect("a note under the stock");
        assert!(n.starts_with("tabs: Bottom Z is 1.000 mm under the stock bottom"), "{n}");
        assert!(n.contains("Tab height 1.500 mm") && n.contains("(Z0.000)") && n.ends_with("Z1.500"), "{n}");
        assert_eq!(note(0.0, 1.5, -1.0, Unit::Millimeters), None, "no note where the height counts from Bottom Z");
    }

    #[test]
    fn a_path_asked_for_tabs_that_cuts_none_says_so() {
        let n = none_cut(4, 1.5).expect("a note where tabs were asked for");
        assert!(n.starts_with("tabs: none are cut") && n.contains("Tab count 4"), "{n}");
        assert_eq!(none_cut(0, 1.5), None, "no tabs asked for");
        assert_eq!(none_cut(4, 0.0), None, "no tab height: none asked for");
    }

    /// #8648: the tabs count from the stock's bottom, as the kernel cut them. A
    /// path that cuts no tab is not raised, and no other kind asks for the lift.
    #[test]
    fn the_lift_reads_the_tabs_that_the_kernel_cut() {
        use crate::operation::{OpType, seed_params};
        let mut params = seed_params(OpType::Contour.ordinal());
        assert_eq!(held(&params), None, "no tabs");
        let OpParams::Contour { tab_count, tab_height, plunge_feed, .. } = &mut params else { panic!("a contour") };
        (*tab_count, *tab_height, *plunge_feed) = (2, 1.5, 300.0);
        let hl = ResolvedHeights { clearance: 25.0, top: Some(0.0), bottom: Some(-10.0), face_top: None, retract: Some(2.0) };
        let stock = Some((Point3::new(0.0, 0.0, -8.0), Point3::new(9.0, 9.0, 0.0)));
        let mut lk = params.generation_links();
        lk.approach.tab_lift_held = held(&params);
        assert_eq!(lift_of(&params, &hl, &lk, stock), None, "no tab is cut");
        lk.approach.tab_lift_held = Some((7, None));
        let want = TabLift::new((25.0, 2.0), (0.0, -10.0), (2, 3.5), 300.0, &lk.approach).map(|l| l.with_ring_cuts(7));
        assert!(want.is_some());
        assert_eq!(lift_of(&params, &hl, &lk, stock), want);
        for kind in [OpType::Slot, OpType::Pocket, OpType::Face] {
            assert_eq!(held(&seed_params(kind.ordinal())), None, "{kind:?} keeps its links");
        }
    }

    /// #8648: the count of the cuts follows a turn that makes chords of an arc, up
    /// to the last cut of a closed loop and no further.
    #[test]
    fn the_count_of_the_cuts_follows_a_turned_path() {
        let at = |x: f64| Point3::new(x, 0.0, 0.0);
        let go = |kind, a: f64, b: f64| Move::new(kind, at(a), at(b), None);
        let path = Toolpath::new(vec![go(MoveKind::Rapid, 0.0, 1.0), go(MoveKind::Feed, 1.0, 2.0), go(MoveKind::Feed, 2.0, 3.0), go(MoveKind::Rapid, 3.0, 4.0), go(MoveKind::Feed, 4.0, 5.0)]);
        // Each cut becomes three.
        let turn = |t: &Toolpath| Toolpath::new(t.moves.iter().flat_map(|m| std::iter::repeat_n(*m, if m.kind == MoveKind::Rapid { 1 } else { 3 })).collect());
        for (cuts, turned) in [(0, 0), (1, 3), (2, 6), (3, 9)] {
            assert_eq!(held_turned(Some((cuts, Some(7.0))), &path, turn), Some((turned, Some(7.0))), "{cuts}");
        }
        assert_eq!(held_turned(None, &path, turn), None);
    }

    /// #9462 (MONOTONE): the count of the cuts is that of #8657 for each path that cuts, and the only
    /// change is a path of held loops with no cut at all: it still carries tabs (the note stays),
    /// and it has no cut of a closed loop, so the first cut of an open run is not one.
    #[test]
    fn no_path_that_cuts_beside_a_tab_loses_its_lift() {
        use crate::links::Links;
        use crate::operation::{OpType, seed_params};
        let at = |z: f64| Point3::new(0.0, 0.0, z);
        let go = |kind, z: f64| Move::new(kind, at(z), at(z), None);
        // The count of #8657.
        let before = |path: &Toolpath, cp: &ContourParams| {
            let top = cp.bottom_z + cp.tab_height;
            let tabs = cp.tab_count > 0
                && (path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.from.z.max(m.to.z) < top - Z_TOL) || path.notes.iter().any(|n| n.ends_with(TABS_HELD_NOTE)));
            if tabs { path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).count().max(1) } else { 0 }
        };
        let cp = |tab_count| ContourParams {
            tool_diameter: 4.0, stock_to_leave: 0.0, clearance_z: 30.0, retract_z: 22.0, top_z: 20.0, bottom_z: 10.0, stepdown: 5.0, feed: 800.0, plunge_feed: 200.0, climb: true,
            side: crate::machining2d::Side::Outside, lead: crate::machining2d::Lead::None, tolerance: 0.01, tab_count, tab_width: 5.0, tab_height: 1.0,
            entry: crate::machining3d::Entry3D::Plunge, helix_radius: 1.0, blend_turns: false, blend_radius: None, links: Links::PLANAR, picks: Default::default(), stock_footprint: None, stock_solid: None,
        };
        let held = || vec![format!("tabs: 4 tabs of 5.000 mm - no bridge fits; {TABS_HELD_NOTE}")];
        let path = |moves: Vec<Move>, notes: Vec<String>| Toolpath { notes, ..Toolpath::new(moves) };
        // The tab top is Z 11.
        let low = |n: usize| (0..n).map(|_| go(MoveKind::Feed, 10.5)).collect::<Vec<_>>();
        let rows = [
            ("no move", 4, path(vec![], vec![]), None),
            ("rapids only", 4, path(vec![go(MoveKind::Rapid, 25.0)], vec![]), None),
            ("cuts above the tabs", 4, path(vec![go(MoveKind::Feed, 15.0)], vec![]), None),
            ("no tabs asked for", 0, path(low(3), vec![]), None),
            ("one cut under the tab top", 4, path(low(1), vec![]), Some(1)),
            ("three cuts and a rapid", 4, path([low(2), vec![go(MoveKind::Rapid, 25.0)], low(1)].concat(), vec![]), Some(3)),
            ("held loop, cuts above it", 4, path(vec![go(MoveKind::Feed, 15.0), go(MoveKind::Feed, 15.0)], held()), Some(2)),
            ("held loops, no cut at all", 4, path(vec![go(MoveKind::Rapid, 25.0)], held()), Some(0)),
            ("held note, tabs not asked for", 0, path(vec![], held()), None),
        ];
        let mut params = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour { tab_count, tab_height, plunge_feed, .. } = &mut params else { panic!("a contour") };
        (*tab_count, *tab_height, *plunge_feed) = (4, 1.0, 300.0);
        let hl = ResolvedHeights { clearance: 30.0, top: Some(20.0), bottom: Some(10.0), face_top: None, retract: Some(22.0) };
        for (word, tabs, path, want) in rows {
            let cp = cp(tabs);
            let got = cuts_tabs(&path, &cp);
            assert_eq!(got, want, "{word}");
            let old = before(&path, &cp);
            assert_eq!(got.is_some(), old > 0, "{word}: the note follows the tabs as before");
            let cuts = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).count();
            assert!(got.is_none() || got == Some(old) || cuts == 0, "{word}: only a path with no cut changes its count: {got:?}, {old}");
            let mut lk = params.generation_links();
            lk.approach.tab_lift_held = Some((got.unwrap_or(0), None));
            let lift = lift_of(&params, &hl, &lk, None);
            // Each path that cuts a tab has its lift, as before; a path with no cut has none.
            assert_eq!(lift.is_some(), got.is_some_and(|n| n > 0), "{word}");
            if got.is_some_and(|n| n > 0) {
                assert_eq!(lift.map(|l| l.plane() > 0.0), Some(true));
            }
        }
    }
}
