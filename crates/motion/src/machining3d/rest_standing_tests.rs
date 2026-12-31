//! #8610: the stock that stands NOW under a descent - the stock before the
//! operation, less the moves the ladder marked as posted - and the straight
//! feed that takes at most one stepdown of it at a time.

use std::cell::Cell;

use super::super::level_ctx::{LevelCtx, plunge_from_top};
use super::super::params::{Entry3D, Pocket3DParams};
use super::{StockNow, deep_bite, standing};
use crate::approach::DEEP_PLUNGE_REFUSAL;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::machining2d::PocketStrategy;
use crate::stock_sim::{Backend, Stock};

const AT: Point2 = Point2 { x: 20.0, y: 20.0 };

/// Run `f` on a level at Z 5 (stepdown 5, a D10 tool with the corner radius
/// `corner`, centre-cutting or not) of a 40 x 40 block that stands to Z 20.
fn on_block(corner: f64, center_cutting: bool, f: impl FnOnce(&LevelCtx, &StockNow, &mut PathBuilder)) {
    let st = Stock::block(Backend::Column, 0.0, 0.0, 40.0, 40.0, 20.0, 0.5).expect("block");
    let cols = st.columns().expect("columns");
    let mut p = Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 10.0,
        stepover: 5.0,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        top_z: 20.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 0.5,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        links: crate::links::Links::ROUGH3D,
    };
    p.links.approach.tool_corner = corner;
    p.links.approach.center_cutting = center_cutting;
    let square = [(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
    let cen = Region::new(vec![Loop::new(square.map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop")]).expect("region");
    let now = StockNow::new();
    let lvl = LevelCtx {
        cen: &cen,
        passes: &[],
        z: 5.0,
        hop_z: 25.0,
        p: &p,
        field: None,
        rest: Some(&cols),
        rest_whole: true,
        now: Some(&now),
        tz: 25.0,
        kept: false,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    };
    let mut b = PathBuilder::new(Point3::new(AT.x, AT.y, 25.0));
    f(&lvl, &now, &mut b);
}

fn cut_at(b: &mut PathBuilder, z: f64) {
    b.push(MoveKind::Plunge, Point3::new(AT.x, AT.y, z), Some(300.0));
}

#[test]
fn the_stock_is_read_less_the_marked_moves_and_never_a_trial_s_own() {
    on_block(0.0, true, |lvl, now, b| {
        let read = |b: &PathBuilder| standing(b, lvl, &[AT], 0.0, 5.0);
        assert_eq!(read(b), 20.0, "the stock before the operation");
        cut_at(b, 10.0);
        assert_eq!(read(b), 20.0, "a trial's own move is not posted yet");
        now.mark(b);
        assert_eq!(read(b), 10.0, "the operation cut there: no second raise");
        // The rim of a disc 2 mm aside still meets the block.
        assert_eq!(standing(b, lvl, &[Point2::new(22.0, 20.0)], 0.0, 5.0), 20.0);
        // A helix of radius 2 about the cut sweeps past its rim too.
        assert_eq!(standing(b, lvl, &[AT], 2.0, 5.0), 20.0);
        assert_eq!(standing(b, lvl, &[AT], 0.0, 12.0), 12.0, "never below the base");
    });
}

#[test]
fn the_cusp_a_ball_left_under_itself_does_not_raise_its_next_descent() {
    on_block(5.0, true, |lvl, now, b| {
        cut_at(b, 10.0);
        now.mark(b);
        let top = standing(b, lvl, &[AT], 0.0, 5.0);
        assert!((top - 10.0).abs() < 1e-6, "the ball's own bed reads as cut to its tip: {top}");
    });
}

fn refused(b: &PathBuilder) -> bool {
    b.notes().iter().any(|n| n.starts_with(DEEP_PLUNGE_REFUSAL))
}

/// Each plunge of `b`, as (from Z, to Z).
fn dives(b: &PathBuilder) -> Vec<(f64, f64)> {
    b.moves().iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.from.z, m.to.z)).collect()
}

#[test]
fn a_straight_feed_through_standing_stock_goes_down_at_the_stepdown() {
    // 15 mm stand at a stepdown of 5: three feeds, each from the plunge
    // height (2 mm) over the floor that the feed before left.
    on_block(0.0, true, |lvl, now, b| {
        now.mark(b);
        assert_eq!(deep_bite(b, lvl, AT, 5.0), Some(15.0));
        plunge_from_top(b, lvl, AT, 300.0);
        assert_eq!(dives(b), vec![(22.0, 15.0), (17.0, 10.0), (12.0, 5.0)], "{:?}", b.moves());
        assert!(!refused(b), "{:?}", b.notes());
        assert!(b.notes().iter().any(|n| n.contains("in steps of one stepdown")), "{:?}", b.notes());
    });
    // One stepdown of it is one feed, as before.
    on_block(0.0, true, |lvl, now, b| {
        cut_at(b, 10.0);
        now.mark(b);
        assert_eq!(deep_bite(b, lvl, AT, 5.0), None);
        plunge_from_top(b, lvl, AT, 300.0);
        assert_eq!(dives(b).len(), 2, "the seed's cut and one plunge: {:?}", b.moves());
        assert!(b.notes().is_empty(), "{:?}", b.notes());
    });
}

#[test]
fn a_tool_that_is_not_centre_cutting_is_refused_there_by_name() {
    on_block(0.0, false, |lvl, now, b| {
        now.mark(b);
        plunge_from_top(b, lvl, AT, 300.0);
        assert!(refused(b), "{:?}", b.notes());
        assert_eq!(dives(b).len(), 1, "no steps: {:?}", b.moves());
    });
}

#[test]
fn a_helix_descent_lifts_its_start_over_standing_stock() {
    use super::super::descent::{Ask, descend};

    // Level at Z 5 with prev_cut at Z 10 (z0 = 12), but the block still stands
    // to Z 20 under the helix orbit: probe_helix must lift from_z to Z 20 so
    // the rapid stops at Z 22 (20 + plunge_height) and the helix starts at Z 20.
    on_block(0.0, true, |lvl, now, b| {
        now.mark(b);
        let pass = [AT, Point2::new(30.0, 20.0)];
        let a = Ask {
            arm: Entry3D::Helix,
            transition: false,
            rest: false,
            entry: AT,
            first_pass: &pass,
            prev_z: 10.0,
            prev_cut: Some(10.0),
            air: false,
            restart: false,
        };
        descend(b, lvl, &a);
        let rapids_below = b.moves().iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < 20.0).count();
        assert_eq!(rapids_below, 0, "rapid must not enter Z 20 standing stock: {:?}", b.moves());
        let helix_top = b
            .moves()
            .iter()
            .find(|m| m.kind == MoveKind::Feed && m.arc.is_some() && m.to.z < m.from.z)
            .map(|m| m.from.z);
        assert_eq!(helix_top, Some(20.0), "helix must start at the Z 20 standing top: {:?}", b.moves());
        assert_eq!(dives(b), vec![(22.0, 20.0)], "rapid margin over standing top: {:?}", b.moves());
    });
}

#[test]
fn an_arc_descent_stands_down_over_standing_stock_and_keeps_rapid_margin_at_top() {
    use super::super::descent::{Ask, descend};

    let pass = [AT, Point2::new(30.0, 20.0)];
    // Stock stands to Z 20 with prev_cut at Z 10 (z0 = 12): the arc stands down
    // to a helix that starts at Z 20, never rapiding into the Z 20 block.
    on_block(0.0, true, |lvl, now, b| {
        now.mark(b);
        let a = Ask {
            arm: Entry3D::Arc,
            transition: false,
            rest: false,
            entry: AT,
            first_pass: &pass,
            prev_z: 10.0,
            prev_cut: Some(10.0),
            air: false,
            restart: false,
        };
        descend(b, lvl, &a);
        let rapids_below = b.moves().iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < 20.0).count();
        assert_eq!(rapids_below, 0, "arc stand-down must not rapid into Z 20 stock: {:?}", b.moves());
        assert!(
            b.notes()
                .iter()
                .any(|n| n.contains("stock stands there that no level above cut") && n.contains("helix entry instead")),
            "{:?}",
            b.notes()
        );
    });
    // Pass restart (z0 = prev_z = 10) where prior cuts left stock right at Z 10:
    // try_push_arc keeps the plunge_height rapid margin (rapid to Z 12, plunge to Z 10).
    on_block(0.0, true, |lvl, now, b| {
        b.push(MoveKind::Feed, Point3::new(10.0, 20.0, 10.0), Some(1000.0));
        b.push(MoveKind::Feed, Point3::new(30.0, 20.0, 10.0), Some(1000.0));
        b.push(MoveKind::Rapid, Point3::new(30.0, 20.0, 25.0), None);
        now.mark(b);
        let n0 = b.moves().len();
        let a = Ask {
            arm: Entry3D::Arc,
            transition: false,
            rest: false,
            entry: AT,
            first_pass: &pass,
            prev_z: 10.0,
            prev_cut: Some(10.0),
            air: false,
            restart: true,
        };
        descend(b, lvl, &a);
        let added = &b.moves()[n0..];
        let min_rapid_z = added.iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!(min_rapid_z >= 12.0 - 1e-6, "restart arc must stop rapid at z0 + plunge_height (12): {added:?}");
        assert!(
            added.iter().any(|m| m.kind == MoveKind::Plunge && (m.from.z - 12.0).abs() < 1e-6 && (m.to.z - 10.0).abs() < 1e-6),
            "restart arc must plunge from 12 to 10 before the arc: {added:?}"
        );
    });
}

#[test]
fn an_arc_stand_down_for_stock_over_arc_top_names_the_stock_not_a_crossing() {
    use super::super::descent::{Ask, descend};

    let square = [(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
    let cen = Region::new(vec![Loop::new(square.map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop")]).expect("region");
    let pass = [AT, Point2::new(30.0, 20.0)];
    let a = Ask {
        arm: Entry3D::Arc,
        transition: false,
        rest: false,
        entry: AT,
        first_pass: &pass,
        prev_z: 10.0,
        prev_cut: Some(10.0),
        air: false,
        restart: false,
    };

    // Case 1 (#9253): tool is not centre-cutting; stock stands at Z 11, which
    // is below z0 (12) but above the capped arc top (5 + 10 * (1 - cos 60 deg) = 10).
    let st = Stock::block(Backend::Column, 0.0, 0.0, 40.0, 40.0, 11.0, 0.5).expect("block");
    let cols = st.columns().expect("columns");
    let mut p = Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 10.0,
        stepover: 5.0,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        top_z: 20.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Arc,
        helix_radius: 0.5,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        links: crate::links::Links::ROUGH3D,
    };
    p.links.approach.center_cutting = false;
    p.links.approach.arc_radius = 10.0;
    p.links.approach.arc_sweep = 60.0;
    let now = StockNow::new();
    let lvl = LevelCtx {
        cen: &cen,
        passes: &[],
        z: 5.0,
        hop_z: 25.0,
        p: &p,
        field: None,
        rest: Some(&cols),
        rest_whole: true,
        now: Some(&now),
        tz: 25.0,
        kept: false,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    };
    let mut b = PathBuilder::new(Point3::new(AT.x, AT.y, 25.0));
    now.mark(&b);
    descend(&mut b, &lvl, &a);
    assert!(
        b.notes().iter().any(|n| n.contains("stock stands over the top of the arc") && n.contains("helix entry instead")),
        "non-centre-cutting stand-down must name standing stock over arc top: {:?}",
        b.notes()
    );
    assert!(
        !b.notes().iter().any(|n| n.contains("cross an earlier cut")),
        "nothing crossed an earlier cut: {:?}",
        b.notes()
    );

    // Case 2: centre-cutting tool whose capped arc top (5 + 6 * 0.5 = 8) sits
    // more than one stepdown (1.0) below stock standing at Z 10 (<= z0 = 12).
    let st2 = Stock::block(Backend::Column, 0.0, 0.0, 40.0, 40.0, 10.0, 0.5).expect("block");
    let cols2 = st2.columns().expect("columns");
    let mut p2 = p;
    p2.links.approach.center_cutting = true;
    p2.links.approach.arc_radius = 6.0;
    p2.stepdown = 1.0;
    let now2 = StockNow::new();
    let lvl2 = LevelCtx { rest: Some(&cols2), now: Some(&now2), p: &p2, ..lvl };
    let mut b2 = PathBuilder::new(Point3::new(AT.x, AT.y, 25.0));
    now2.mark(&b2);
    descend(&mut b2, &lvl2, &a);
    assert!(
        b2.notes().iter().any(|n| n.contains("stock stands over the top of the arc")),
        "deep-bite stand-down over arc top must name standing stock: {:?}",
        b2.notes()
    );
    assert!(
        !b2.notes().iter().any(|n| n.contains("cross an earlier cut")),
        "nothing crossed an earlier cut: {:?}",
        b2.notes()
    );
}
