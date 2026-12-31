//! The lift beside tabbed levels on paths laid by hand (#8648).
//! Provenance: our own rule and inputs; no vendor material consulted.

use super::*;
use crate::cl::{CompSide, CompSpan};
use crate::feed_start::FeedStart;

const NONE: fn(&[Move]) -> bool = |_| false;

/// Clearance 25, retract 2, Top Z 0, Bottom Z -9, tabs 2 high, plunge height 5.
fn lift(material: Option<f64>) -> TabLift {
    let ap = Approach { material_top: material, plunge_height: 5.0, ..Approach::DEFAULT };
    TabLift::new((25.0, 2.0), (0.0, -9.0), (2, 2.0), 100.0, &ap).unwrap()
}

fn at(x: f64, z: f64) -> Point3 {
    Point3::new(x, 0.0, z)
}

/// Two cuts at `a` and `b` with a rapid across at `z` between them.
fn link(a: f64, z: f64, b: f64) -> Toolpath {
    let feed = Some(500.0);
    Toolpath::new(vec![
        Move::new(MoveKind::Feed, at(0.0, a), at(10.0, a), feed),
        Move::new(MoveKind::Feed, at(10.0, a), at(10.0, z), feed),
        Move::new(MoveKind::Rapid, at(10.0, z), at(20.0, z), None),
        Move::new(MoveKind::Plunge, at(20.0, z), at(20.0, b), Some(100.0)),
        Move::new(MoveKind::Feed, at(20.0, b), at(30.0, b), feed),
    ])
}

fn planes(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| across(m)).map(|m| m.to.z).collect()
}

#[test]
fn the_rapid_rises_beside_a_tabbed_level_and_only_there() {
    // -7 is the top of the tabs: that level is whole.
    for (a, b, plane) in [(-9.0, -3.0, 5.0), (-3.0, -9.0, 5.0), (-7.0, -3.0, 2.0)] {
        let base = link(a, 2.0, b);
        let mut t = base.clone();
        lift(None).raise(&mut t, NONE);
        assert_eq!(planes(&t), [plane], "{a} to {b}");
        assert!(t.is_chained());
        let feeds = |t: &Toolpath| t.moves.iter().filter(|m| m.kind != MoveKind::Rapid).copied().collect::<Vec<_>>();
        assert_eq!(feeds(&t), feeds(&base), "each feed stays");
    }
}

/// Stock stated to Z 4 over a rapid at Z 2: the last two millimetres are fed.
#[test]
fn the_rapid_down_stops_on_the_stock() {
    let mut t = link(-9.0, 2.0, -9.0);
    lift(Some(4.0)).raise(&mut t, NONE);
    let legs: Vec<_> = t.moves[2..6].iter().map(|m| (m.kind, m.to.z)).collect();
    assert_eq!(legs, [(MoveKind::Rapid, 9.0), (MoveKind::Rapid, 9.0), (MoveKind::Rapid, 4.0), (MoveKind::Plunge, 2.0)]);
    assert_eq!(t.moves[5].feed, Some(100.0));
}

#[test]
fn a_rapid_at_the_plane_and_the_low_hop_over_a_tab_stay() {
    for z in [5.0, 9.0, -6.0] {
        let base = link(-9.0, z, -9.0);
        let mut t = base.clone();
        lift(None).raise(&mut t, NONE);
        assert_eq!(t, base, "Z {z}");
    }
}

#[test]
fn a_lift_that_hits_something_is_left_out_with_a_note() {
    let base = link(-9.0, 2.0, -9.0);
    let mut t = base.clone();
    lift(None).raise(&mut t, |legs| legs.iter().any(|m| m.to.z > 4.0));
    assert_eq!(t.moves, base.moves);
    assert_eq!(t.notes, [TAB_LIFT_LEFT]);
}

/// The spans that the control compensates keep their moves.
#[test]
fn the_compensated_spans_move_with_their_moves() {
    let mut t = link(-9.0, 2.0, -9.0);
    let span = |i: usize, t: &Toolpath| CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first: i, last: i, programmed: vec![t.moves[i]] };
    t.comps = vec![span(0, &t), span(4, &t)];
    lift(None).raise(&mut t, NONE);
    assert_eq!([(t.comps[0].first, t.comps[0].last), (t.comps[1].first, t.comps[1].last)], [(0, 0), (6, 6)]);
}

/// The plane: the plunge height over the stock, a higher stated feed start,
/// never over clearance.
#[test]
fn the_plane_and_the_stock_are_the_stated_ones() {
    let of = |ap: Approach, tabs: u32| TabLift::new((25.0, 2.0), (0.0, -9.0), (tabs, 2.0), 100.0, &ap);
    let ap = Approach { plunge_height: 5.0, ..Approach::DEFAULT };
    let plane = |ap: Approach| of(ap, 2).map(|l| (l.plane, l.stock));
    assert_eq!(plane(ap), Some((5.0, 0.0)));
    assert_eq!(plane(Approach { feed_start: FeedStart::AboveMaterial(8.0), ..ap }), Some((8.0, 0.0)));
    assert_eq!(plane(Approach { feed_start: FeedStart::AboveMaterial(1.0), ..ap }), Some((5.0, 0.0)));
    assert_eq!(plane(Approach { material_top: Some(22.0), ..ap }), Some((25.0, 22.0)));
    assert_eq!(plane(Approach { stock_top: Some(4.0), ..ap }), Some((9.0, 4.0)));
    assert_eq!(plane(Approach { stock_top: Some(1.0), stay_down_top: Some(4.0), ..ap }), Some((9.0, 4.0)));
    assert_eq!(plane(Approach { stock_top: Some(-4.0), ..ap }), Some((5.0, 0.0)));
    assert_eq!(plane(Approach { stock_top: Some(4.0), material_top: Some(6.0), ..ap }), Some((11.0, 6.0)));
    assert_eq!(of(ap, 0), None);
    assert_eq!(TabLift::new((25.0, f64::NAN), (0.0, f64::NAN), (2, 2.0), 100.0, &ap), None);
}

/// A run after the cuts of the closed loops has no tab, also under their top.
#[test]
fn a_rapid_between_open_runs_stays() {
    let base = link(-9.0, 2.0, -9.0);
    for (cuts, plane) in [(0, 2.0), (1, 5.0), (4, 5.0)] {
        let mut t = base.clone();
        assert_eq!(lift(None).with_ring_cuts(cuts).raise(&mut t, NONE), usize::from(plane > 2.0));
        assert_eq!(planes(&t), [plane], "{cuts} cuts of closed loops");
    }
}

/// A rapid that hits something at its own plane is not taken off it.
#[test]
fn a_rapid_that_hits_something_now_stays() {
    let base = link(-9.0, 2.0, -9.0);
    let mut t = base.clone();
    assert_eq!(lift(None).raise(&mut t, |moves| moves.len() == 1), 0);
    assert_eq!(t.moves, base.moves);
    assert_eq!(t.notes, [TAB_LIFT_LEFT]);
}

#[test]
fn the_added_plunge_takes_the_slower_feed() {
    for (entry, feed) in [(0.0, 100.0), (60.0, 60.0), (300.0, 100.0)] {
        let ap = Approach { material_top: Some(4.0), plunge_height: 5.0, plunge_feed: entry, ..Approach::DEFAULT };
        let lift = TabLift::new((25.0, 2.0), (0.0, -9.0), (2, 2.0), 100.0, &ap).unwrap();
        let mut t = link(-9.0, 2.0, -9.0);
        lift.raise(&mut t, NONE);
        assert_eq!(t.moves[5].feed, Some(feed), "entry {entry}");
    }
}

/// Two rapids across with no cut between them are one link.
#[test]
fn a_link_of_two_rapids_across_rises_whole() {
    let feed = Some(500.0);
    let mut t = Toolpath::new(vec![
        Move::new(MoveKind::Feed, at(0.0, -9.0), at(0.0, 2.0), feed),
        Move::new(MoveKind::Rapid, at(0.0, 2.0), at(10.0, 2.0), None),
        Move::new(MoveKind::Rapid, at(10.0, 2.0), at(20.0, 2.0), None),
        Move::new(MoveKind::Plunge, at(20.0, 2.0), at(20.0, -3.0), feed),
    ]);
    assert_eq!(lift(None).raise(&mut t, NONE), 2);
    assert_eq!(planes(&t), [5.0, 5.0]);
}

/// Stock that stands between the cuts counts, also where the levels read less.
#[test]
fn the_stock_in_the_box_of_the_path_counts() {
    let ap = Approach { stock_top: Some(-4.0), plunge_height: 5.0, tab_lift_held: Some((3, Some(8.0))), ..Approach::DEFAULT };
    let lift = TabLift::new((25.0, 2.0), (0.0, -9.0), (2, 2.0), 100.0, &ap).unwrap();
    assert_eq!((lift.plane, lift.stock), (13.0, 8.0));
}
