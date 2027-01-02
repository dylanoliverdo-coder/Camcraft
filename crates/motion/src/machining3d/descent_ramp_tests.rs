//! The Ramp arm of the 3-D ladder with no ramp angle (#10184), on
//! hand-built levels.
//! Gate map: covers camcraft_motion::machining3d (descent, descent_ramp,
//! reentry).
//! Provenance: our own tests; no vendor material.

use super::super::descent::{Ask, descend, start};
use super::super::descent_retry::tests::{ask, base_params, ctx, rect};
use super::super::level_ctx::LevelCtx;
use super::super::params::{Entry3D, Pocket3DParams};
use super::super::reentry::reenter;
use super::super::rest_standing::StockNow;
use super::super::shell::Field;
use super::{LOOK_FIRST, last_drop, refuse};
use crate::approach::{CENTER_CUT_REFUSAL, NO_RAMP_NO_HELIX, RAMP_ENTRY_REFUSAL};
use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::PocketStrategy;
use crate::stock_sim::{Backend, Stock};

/// The steepest straight feed down of `moves`, in degrees.
fn steepest(moves: &[Move]) -> f64 {
    let feeds = moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none() && m.to.z < m.from.z - 1e-9 && m.to.z < 10.0 - 1e-6);
    feeds.map(|m| (m.from.z - m.to.z).atan2((m.to.x - m.from.x).hypot(m.to.y - m.from.y)).to_degrees()).fold(0.0, f64::max)
}

/// #10184: a Ramp with no angle whose chord is steep zig-zags along the
/// first cut at the default angle, whatever angle the level link has, and
/// `start` aims a keep-down link there.
#[test]
fn a_steep_chord_with_no_ramp_angle_zigzags_at_the_default_angle() {
    let cen = rect(0.0, 0.0, 12.0, 6.0);
    let passes = [vec![Point2::new(5.0, 3.0), Point2::new(11.0, 3.0)]];
    let mut p = base_params(Entry3D::Ramp, 0.0);
    p.links.ramp_angle = 30.0;
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Ramp, Point2::new(5.0, 3.0), &passes[0]);
    let leg = Point2::new(1.0, 3.0);
    assert_eq!(start(&lvl, &a, leg), a.entry, "the link reaches the ramp's own start");
    let mut b = PathBuilder::new(Point3::new(leg.x, leg.y, 16.0));
    descend(&mut b, &lvl, &a);
    let deg = steepest(b.moves());
    assert!(deg > 2.9 && deg <= 3.0 + 1e-6, "{deg}: {:?}", b.moves());
    assert!(b.notes().is_empty(), "{:?}", b.notes());
    let end = b.at();
    assert_eq!((end.x, end.y, end.z), (5.0, 3.0, 9.3));
}

/// #10184: with no ramp and no helix the operation is refused by name: by
/// the ramp's own refusal, or by the centre-cutting law; nothing is fed down.
#[test]
fn a_ramp_with_no_angle_and_no_room_is_refused_by_name() {
    let cen = rect(0.0, 0.0, 0.4, 0.4);
    let passes = [vec![Point2::new(0.2, 0.2), Point2::new(0.3, 0.2)]];
    for (centre, why) in [(true, NO_RAMP_NO_HELIX), (false, CENTER_CUT_REFUSAL)] {
        for restart in [false, true] {
            let mut p = base_params(Entry3D::Ramp, 0.0);
            p.links.approach.center_cutting = centre;
            let lvl = ctx(&cen, &passes, &p);
            let a = Ask { restart, ..ask(Entry3D::Ramp, Point2::new(0.2, 0.2), &passes[0]) };
            let mut b = PathBuilder::new(Point3::new(0.1, 0.2, 16.0));
            descend(&mut b, &lvl, &a);
            assert!(b.notes().iter().any(|n| n.starts_with(why)), "{centre} {restart}: {:?}", b.notes());
            assert!(b.moves().iter().all(|m| m.kind == MoveKind::Rapid), "{centre} {restart}: {:?}", b.moves());
        }
    }
}

/// #10184: a pass start inside a level with no room for a ramp or a helix.
/// Only the closing leg of the own rest passes keeps the named plunge
/// there, through at most one stepdown (0.7 mm; #8610). A deeper bite, the
/// stock of the program ahead and a plain level are refused by name.
#[test]
fn only_a_closing_leg_keeps_the_plunge_at_a_restart_and_through_one_stepdown() {
    let cen = rect(0.0, 0.0, 0.4, 0.4);
    let passes = [vec![Point2::new(0.2, 0.2), Point2::new(0.3, 0.2)]];
    let p = base_params(Entry3D::Ramp, 0.0);
    for (what, stock_top, whole, kept) in [
        ("closing leg, 0.7 mm", Some(10.0), false, true),
        ("closing leg, 1.7 mm", Some(11.0), false, false),
        ("the program ahead, 0.7 mm", Some(10.0), true, false),
        ("a plain level", None, false, false),
    ] {
        let st = Stock::block(Backend::Column, -10.0, -10.0, 10.0, 10.0, stock_top.unwrap_or(10.0), 0.5).expect("block");
        let cols = st.columns().expect("columns");
        let now = StockNow::new();
        let lvl = LevelCtx { rest: stock_top.map(|_| &cols), rest_whole: whole, now: Some(&now), ..ctx(&cen, &passes, &p) };
        let a = Ask { restart: true, ..ask(Entry3D::Plunge, Point2::new(0.2, 0.2), &passes[0]) };
        let mut b = PathBuilder::new(Point3::new(0.2, 0.2, 16.0));
        now.mark(&b);
        let re = reenter(&mut b, &lvl, &a, Entry3D::Ramp, &[]);
        let said = |w: &str| b.notes().iter().any(|n| n.contains(w));
        assert_eq!(re.is_none(), kept, "{what}: {:?}", b.notes());
        assert_eq!((said("plunged there"), said(NO_RAMP_NO_HELIX)), (kept, !kept), "{what}: {:?}", b.notes());
        assert!(b.moves().iter().all(|m| m.kind == MoveKind::Rapid), "{what}: {:?}", b.moves());
    }
}

/// #10184: a column that an earlier cut at the level cleared is not stock:
/// the dive stands in there, named, and the operation is not refused.
#[test]
fn a_ramp_with_no_angle_and_no_room_dives_only_down_a_cleared_column() {
    let cen = rect(0.0, 0.0, 0.4, 0.4);
    let passes = [vec![Point2::new(0.2, 0.2), Point2::new(0.3, 0.2)]];
    let p = base_params(Entry3D::Ramp, 0.0);
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Ramp, Point2::new(0.2, 0.2), &passes[0]);
    let mut b = PathBuilder::new(Point3::new(-5.0, -0.8, 9.3));
    for (x, y) in [(5.0, -0.8), (5.0, 0.2), (-5.0, 0.2), (-5.0, 1.2), (5.0, 1.2)] {
        b.push(MoveKind::Feed, Point3::new(x, y, 9.3), Some(400.0));
    }
    b.push(MoveKind::Rapid, Point3::new(5.0, 1.2, 16.0), None);
    descend(&mut b, &lvl, &a);
    assert!(b.notes().iter().any(|n| n.contains("axial dive on the floor instead")), "{:?}", b.notes());
    assert!(!b.notes().iter().any(|n| n.starts_with("entry refused")), "{:?}", b.notes());
}

/// #10184: a helix that fits only in a room round the corner does not link
/// to the pass start: the tool would go straight down into the stock there.
/// `dives` sees it, and the operation is refused.
#[test]
fn a_helix_that_would_dive_again_at_the_pass_start_does_not_stand_in() {
    let at = |x, y| Point2::new(x, y);
    let cen = Region::new(vec![
        Loop::new(vec![at(-0.2, -0.2), at(10.0, -0.2), at(10.0, -8.0), at(16.0, -8.0), at(16.0, 0.2), at(-0.2, 0.2)]).expect("loop"),
    ])
    .expect("region");
    let passes = [vec![at(0.0, 0.0), at(0.1, 0.0)]];
    let p = base_params(Entry3D::Ramp, 0.0);
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Ramp, at(0.0, 0.0), &passes[0]);
    // The fixture: the same helix as the user's own entry does dive there.
    let helix_entry = ask(Entry3D::Helix, at(0.0, 0.0), &passes[0]);
    let mut b = PathBuilder::new(Point3::new(0.1, 0.0, 16.0));
    descend(&mut b, &lvl, &helix_entry);
    let into = |m: &Move| m.kind == MoveKind::Plunge && (m.to.x, m.to.y, m.to.z) == (0.0, 0.0, 9.3);
    assert!(b.moves().iter().any(into), "the fixture has a second dive: {:?}", b.moves());

    let mut b = PathBuilder::new(Point3::new(0.1, 0.0, 16.0));
    descend(&mut b, &lvl, &a);
    assert!(!b.moves().iter().any(into), "{:?}", b.moves());
    assert!(b.notes().iter().any(|n| n.starts_with(NO_RAMP_NO_HELIX)), "{:?}", b.notes());
}

/// #10184: the refusal names a way out that keeps the Ramp with no angle,
/// and says what the other ways do. It never offers them.
#[test]
fn the_refusal_names_a_way_out_that_does_not_dive() {
    let cen = rect(0.0, 0.0, 0.4, 0.4);
    let passes = [vec![Point2::new(0.2, 0.2), Point2::new(0.3, 0.2)]];
    let at = |x, y| Point3::new(x, y, 9.0);
    let field = Field::new(&[Triangle::new(at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0))]).expect("a small model");
    for (strategy, shell, way) in [
        (PocketStrategy::OffsetRings, false, "; try the Waterline strategy or a smaller helix radius. "),
        (PocketStrategy::Waterline, false, "; try a smaller helix radius. "),
        (PocketStrategy::OffsetRings, true, "; turn Offset shells off. "),
    ] {
        let p = Pocket3DParams { strategy, ..base_params(Entry3D::Ramp, 0.0) };
        let lvl = LevelCtx { field: shell.then_some(&field), ..ctx(&cen, &passes, &p) };
        let mut b = PathBuilder::new(Point3::new(0.2, 0.2, 16.0));
        refuse(&mut b, &lvl, "a pass start");
        let said = &b.notes()[0];
        assert!(said.starts_with(NO_RAMP_NO_HELIX) && said.contains(way) && said.ends_with(LOOK_FIRST), "{said}");
        assert!(!said.contains("or another entry"), "{said}");
    }
    // The text that 2-D shares stays, and starts with the same words.
    assert_eq!(RAMP_ENTRY_REFUSAL, format!("{NO_RAMP_NO_HELIX}; try a smaller helix radius or another entry"));
}

/// A deep floor whose top stands at Z 9 near the origin and nowhere else: a shell
/// at the plane Z 9.3 lands on Z 9 there and a full stepdown under the plane
/// (Z 8.6) from 6 mm away.
fn bump() -> Field {
    let at = |x, y| Point3::new(x, y, 9.0);
    let low = |x, y| Point3::new(x, y, 5.0);
    let floor = Triangle::new(low(-90.0, -90.0), low(270.0, -90.0), low(-90.0, 270.0));
    Field::new(&[floor, Triangle::new(at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0))]).expect("a small model")
}

/// #10184: a helix that lands right ON the pass start is no way in either
/// where the first cut then drops onto the shell: `last_drop` reads the first
/// tool diameter of the cut. A cleared column is no drop into stock.
#[test]
fn the_first_cut_behind_a_helix_is_part_of_the_way_in() {
    let (cen, field, p) = (rect(-30.0, -30.0, 60.0, 30.0), bump(), base_params(Entry3D::Ramp, 0.0));
    for (x, cleared, drops) in [(5.0, false, true), (5.0, true, false), (20.0, false, false)] {
        let passes = [vec![Point2::new(x, 0.0), Point2::new(x + 9.0, 0.0)]];
        let lvl = LevelCtx { field: Some(&field), ..ctx(&cen, &passes, &p) };
        let a = ask(Entry3D::Ramp, passes[0][0], &passes[0]);
        let mut b = PathBuilder::new(Point3::new(x - 2.0, 0.0, 8.6));
        if cleared {
            b.push(MoveKind::Feed, Point3::new(x + 12.0, 0.0, 8.6), Some(400.0));
            b.push(MoveKind::Rapid, Point3::new(x, 0.0, 16.0), None);
        }
        b.push(MoveKind::Rapid, Point3::new(x, 0.0, lvl.tip(a.entry, 0.0)), None);
        let got = last_drop(&b, &lvl, &a, b.moves().len());
        assert_eq!(got.is_some(), drops, "x {x}, cleared {cleared}: {got:?}");
        if let Some(m) = got {
            assert!((m.from.z - 9.0).abs() < 1e-9 && (m.to.z - 8.6).abs() < 1e-9, "{m:?}");
        }
        assert_eq!(lvl.settle.get(), 0.0, "the copy owes nothing");
    }
}

/// #10184: a level of the own rest passes keeps its straight dive (#8610),
/// and a Ramp with no angle is told so. The other entries read as before.
#[test]
fn the_straight_dive_of_a_rest_level_is_named_for_a_ramp_with_no_angle() {
    let cen = rect(0.0, 0.0, 12.0, 6.0);
    let passes = [vec![Point2::new(5.0, 3.0), Point2::new(11.0, 3.0)]];
    for (arm, angle, named) in [(Entry3D::Ramp, 0.0, true), (Entry3D::Ramp, 3.0, false), (Entry3D::Helix, 0.0, false)] {
        let p = base_params(arm, angle);
        let lvl = ctx(&cen, &passes, &p);
        let mut b = PathBuilder::new(Point3::new(1.0, 3.0, 16.0));
        descend(&mut b, &lvl, &Ask { rest: true, ..ask(arm, passes[0][0], &passes[0]) });
        assert!(b.moves().iter().any(|m| m.kind == MoveKind::Plunge), "{:?}", b.moves());
        assert_eq!(b.notes().iter().any(|n| n.contains("rest passes go straight down")), named, "{arm:?} {angle}: {:?}", b.notes());
    }
}
