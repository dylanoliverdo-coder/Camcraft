//! The crossing-free retry of each descent arm (#6489): the elevated try
//! crosses an earlier descent and the prior plane's does not, or both do.

use std::cell::Cell;

use super::super::descent::{Ask, descend};
use super::super::descent_ramp::zig_fallback;
use super::super::level_ctx::LevelCtx;
use super::super::params::{Entry3D, Pocket3DParams};
use crate::approach::Approach;
use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::Links;
use crate::machining2d::{PocketStrategy, moves_cross_prior};

pub(in crate::machining3d) fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])
        .expect("loop"),
    ])
    .expect("region")
}

pub(in crate::machining3d) fn base_params(arm: Entry3D, ramp_angle: f64) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach = Approach {
        helix_angle: 3.0,
        helix_pitch: 0.4,
        ramp_angle,
        ramp_feed: 150.0,
        plunge_feed: 120.0,
        plunge_height: 2.0,
        ..Approach::DEFAULT
    };
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        top_z: 14.0,
        bottom_z: 4.0,
        stepdown: 0.7,
        feed: 400.0,
        plunge_feed: 120.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: Some(16.0),
        entry: arm,
        helix_radius: 1.0,
        optimal_load: 0.15,
        links,
    }
}

pub(in crate::machining3d) fn ctx<'a>(cen: &'a Region, passes: &'a [Vec<Point2>], p: &'a Pocket3DParams) -> LevelCtx<'a> {
    LevelCtx {
        cen,
        passes,
        z: 9.3,
        hop_z: 16.0,
        p,
        field: None,
        rest: None,
        rest_whole: false,
        now: None,
        tz: 16.0,
        kept: false,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    }
}

pub(in crate::machining3d) fn ask<'a>(arm: Entry3D, entry: Point2, first_pass: &'a [Point2]) -> Ask<'a> {
    Ask {
        arm,
        transition: false,
        rest: false,
        entry,
        first_pass,
        prev_z: 10.0,
        prev_cut: Some(10.0),
        air: false,
        restart: false,
    }
}

fn has_retry_plunge(moves: &[Move], pz: f64, h: f64, is_arm: impl Fn(&Move) -> bool) -> bool {
    let same_xy = |a: Point3, b: Point3| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6;
    moves.windows(3).any(|w| {
        w[0].kind == MoveKind::Rapid
            && w[1].kind == MoveKind::Plunge
            && same_xy(w[0].to, w[1].from)
            && same_xy(w[1].from, w[1].to)
            && (w[1].from.z - (pz + h)).abs() < 1e-4
            && (w[1].to.z - pz).abs() < 1e-4
            && is_arm(&w[2])
    })
}

#[test]
fn helix_prior_plane_retry_and_double_crossing_fallback() {
    let cen = rect(0.0, 0.0, 2.4, 2.4);
    let pass = vec![Point2::new(0.2, 1.2), Point2::new(2.2, 1.2)];
    let passes = [pass];
    let p = base_params(Entry3D::Helix, 3.0);
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Helix, Point2::new(0.2, 1.2), &passes[0]);
    let seed = |z_hi: f64, z_lo: f64| {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 16.0));
        for y in [0.4, 0.8, 1.2, 1.6, 2.0] {
            b.push(MoveKind::Rapid, Point3::new(0.0, y, z_hi), None);
            b.push(MoveKind::Feed, Point3::new(2.4, y, z_lo), Some(400.0));
        }
        b.push(MoveKind::Rapid, Point3::new(0.2, 1.2, 16.0), None);
        b
    };
    // Prior descents Z 11.5..10.5 cross the elevated bore only -> retries from prev_cut 10.0.
    let mut b = seed(11.5, 10.5);
    let n0 = b.moves().len();
    descend(&mut b, &lvl, &a);
    let added = &b.moves()[n0..];
    assert!(!moves_cross_prior(added, &b.moves()[..n0]), "helix retry must not cross");
    assert!(b.notes().is_empty(), "expected clean helix retry, not fallback: {:?}", b.notes());
    assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.arc.is_some() && m.to.z < m.from.z));
    // Prior descents Z 9.9..9.4 cross both elevated and prev_cut helices -> stands down with plain-ladder bore note.
    let mut b2 = seed(9.9, 9.4);
    let n2 = b2.moves().len();
    descend(&mut b2, &lvl, &a);
    assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]), "helix stand-down must not cross");
    assert!(b2.notes().iter().any(|n| n.contains("the bore would cross an earlier cut")), "{:?}", b2.notes());
}

#[test]
fn zig_ramp_prior_plane_retry_and_double_crossing_fallback() {
    let cen = rect(0.0, 0.0, 12.0, 6.0);
    let pass = vec![Point2::new(1.0, 3.0), Point2::new(10.0, 3.0)];
    let passes = [pass];
    let p = base_params(Entry3D::Ramp, 3.0);
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Ramp, Point2::new(1.0, 3.0), &passes[0]);

    // Elevated zig crosses prior descent Z 11.5..10.5 -> retries from prev_cut 10.0.
    let mut b = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
    b.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 11.5), None);
    b.push(MoveKind::Feed, Point3::new(5.0, 5.5, 10.5), Some(400.0));
    b.push(MoveKind::Rapid, Point3::new(5.0, 5.5, 16.0), None);
    let n0 = b.moves().len();
    descend(&mut b, &lvl, &a);
    let added = &b.moves()[n0..];
    assert!(!moves_cross_prior(added, &b.moves()[..n0]));
    assert!(b.notes().is_empty(), "expected zig retry without fallback: {:?}", b.notes());
    assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.to.z < m.from.z && m.to.x > m.from.x));

    // Both elevated and prev_cut zig cross Z 9.9..9.4 -> stands down to fallback.
    let mut b2 = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
    b2.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 9.9), None);
    b2.push(MoveKind::Feed, Point3::new(5.0, 5.5, 9.4), Some(400.0));
    b2.push(MoveKind::Rapid, Point3::new(5.0, 5.5, 16.0), None);
    let n2 = b2.moves().len();
    descend(&mut b2, &lvl, &a);
    assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]));
    assert!(b2.notes().iter().any(|n| n.contains("the ramp would cross an earlier cut")), "{:?}", b2.notes());
}

#[test]
fn diag_ramp_prior_plane_retry_and_double_crossing_fallback() {
    // #10184: the one chord stands only at 3 deg or less: 60 mm for the 2.7 mm
    // from the plunge height over the plane above.
    let cen = rect(0.0, 0.0, 70.0, 6.0);
    let pass = vec![Point2::new(61.0, 3.0), Point2::new(69.0, 3.0)];
    let passes = [pass];
    let p = base_params(Entry3D::Ramp, 0.0);
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Ramp, Point2::new(61.0, 3.0), &passes[0]);

    // Elevated diagonal (1,3)->(61,3) crosses Z 11.5..10.5 -> retries from prev_cut 10.0.
    let mut b = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
    b.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 11.5), None);
    b.push(MoveKind::Feed, Point3::new(5.0, 5.5, 10.5), Some(400.0));
    b.push(MoveKind::Rapid, Point3::new(1.0, 3.0, 16.0), None);
    let n0 = b.moves().len();
    descend(&mut b, &lvl, &a);
    let added = &b.moves()[n0..];
    assert!(!moves_cross_prior(added, &b.moves()[..n0]));
    assert!(b.notes().is_empty(), "expected diag-ramp retry without fallback: {:?}", b.notes());
    assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.to.z < m.from.z && m.to.x > m.from.x));

    // Both elevated and prev_cut diagonals cross Z 9.9..9.4 -> the ramp along the first cut stands.
    let mut b2 = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
    b2.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 9.9), None);
    b2.push(MoveKind::Feed, Point3::new(5.0, 5.5, 9.4), Some(400.0));
    b2.push(MoveKind::Rapid, Point3::new(1.0, 3.0, 16.0), None);
    let n2 = b2.moves().len();
    descend(&mut b2, &lvl, &a);
    assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]));
    let zig: Vec<&Move> = b2.moves()[n2..].iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(!zig.is_empty() && zig.iter().all(|m| m.from.x >= 61.0 && m.to.x >= 61.0), "along the first cut: {zig:?}");
}

#[test]
fn arc_entry_prior_plane_retry_and_double_crossing_fallback() {
    let cen = rect(0.0, 0.0, 20.0, 10.0);
    let pass = vec![Point2::new(10.0, 5.0), Point2::new(16.0, 5.0)];
    let passes = [pass];
    let p = base_params(Entry3D::Arc, 3.0);
    let lvl = ctx(&cen, &passes, &p);
    let a = ask(Entry3D::Arc, Point2::new(10.0, 5.0), &passes[0]);

    // Prior descent Z 11.5..10.5 crosses the arc lead behind (10, 5) -> retries from prev_cut 10.0.
    let mut b = PathBuilder::new(Point3::new(8.5, 1.0, 16.0));
    b.push(MoveKind::Rapid, Point3::new(8.5, 1.0, 11.5), None);
    b.push(MoveKind::Feed, Point3::new(8.5, 9.0, 10.5), Some(400.0));
    b.push(MoveKind::Rapid, Point3::new(8.5, 9.0, 16.0), None);
    let n0 = b.moves().len();
    descend(&mut b, &lvl, &a);
    let added = &b.moves()[n0..];
    assert!(!moves_cross_prior(added, &b.moves()[..n0]));
    assert!(b.notes().is_empty(), "expected arc retry without fallback: {:?}", b.notes());
    assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.to.z < m.from.z && m.to.x > m.from.x));

    // Prior descent Z 9.9..9.4 crosses both elevated and prev_cut arcs -> stands down to fallback.
    let mut b2 = PathBuilder::new(Point3::new(9.2, 1.0, 16.0));
    b2.push(MoveKind::Rapid, Point3::new(9.2, 1.0, 9.9), None);
    b2.push(MoveKind::Feed, Point3::new(9.2, 9.0, 9.4), Some(400.0));
    b2.push(MoveKind::Rapid, Point3::new(9.2, 9.0, 16.0), None);
    let n2 = b2.moves().len();
    descend(&mut b2, &lvl, &a);
    assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]));
    assert!(b2.notes().iter().any(|n| n.contains("the arc entry would cross an earlier cut")), "{:?}", b2.notes());
}

#[test]
fn zig_fallback_keeps_approach_angle_on_transitions() {
    let cen = rect(0.0, 0.0, 20.0, 10.0);
    let pass = vec![Point2::new(1.0, 5.0), Point2::new(18.0, 5.0)];
    let passes = [pass];
    let mut p = base_params(Entry3D::Helix, 2.0);
    p.links.ramp_angle = 10.0;
    let lvl = ctx(&cen, &passes, &p);
    let mut a_plain = ask(Entry3D::Helix, Point2::new(1.0, 5.0), &passes[0]);
    let mut a_trans = ask(Entry3D::Helix, Point2::new(1.0, 5.0), &passes[0]);
    a_plain.transition = false;
    a_trans.transition = true;
    assert_eq!(zig_fallback(&lvl, &a_plain), zig_fallback(&lvl, &a_trans));
}

fn kept_ctx<'a>(cen: &'a Region, passes: &'a [Vec<Point2>], p: &'a Pocket3DParams, prev_z: f64) -> LevelCtx<'a> {
    LevelCtx {
        cen,
        passes,
        z: 9.3,
        hop_z: p.retract_z.unwrap_or(p.clearance_z),
        p,
        field: None,
        rest: None,
        rest_whole: false,
        now: None,
        tz: prev_z,
        kept: true,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    }
}

fn assert_kept_hop_stops_at_margin(added: &[Move], hop_z: f64, min_rapid: f64, target_z: f64) {
    assert!(
        added.iter().any(|m| m.kind == MoveKind::Rapid && (m.to.z - hop_z).abs() < 1e-6),
        "expected a hop up to {hop_z}: {added:?}"
    );
    for m in added {
        if m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-6 {
            assert!(
                m.to.z >= min_rapid - 1e-6,
                "hop rapid down to {:.3} fell below margin {:.3}: {added:?}",
                m.to.z,
                min_rapid
            );
        }
    }
    assert!(
        added.iter().any(|m| m.kind == MoveKind::Plunge && (m.from.z - min_rapid).abs() < 1e-6 && (m.to.z - target_z).abs() < 1e-6),
        "expected vertical feed from {min_rapid:.3} to {target_z:.3}: {added:?}"
    );
}

#[test]
fn kept_hop_traverse_callers_stop_at_plunge_height_or_retract_plane() {
    let cen = rect(0.0, 0.0, 20.0, 10.0);
    let pass = vec![Point2::new(10.0, 5.0), Point2::new(16.0, 5.0)];
    let passes = [pass];

    // 1. Arc descent after a KeepDown link that landed off l.start: stops at prev_z + h = 12.0, feeds to 10.0.
    let p_arc = base_params(Entry3D::Arc, 3.0);
    let lvl = kept_ctx(&cen, &passes, &p_arc, 10.0);
    let a = ask(Entry3D::Arc, Point2::new(10.0, 5.0), &passes[0]);
    let mut b = PathBuilder::new(Point3::new(10.0, 5.0, 10.0));
    descend(&mut b, &lvl, &a);
    assert_kept_hop_stops_at_margin(b.moves(), 16.0, 12.0, 10.0);

    // 2. Retract plane lower than prev_z + plunge_height (hop_z = 11.0 < 12.0): stops at 11.0, feeds to 10.0.
    let mut p_low_hop = base_params(Entry3D::Arc, 3.0);
    p_low_hop.retract_z = Some(11.0);
    let lvl_low = kept_ctx(&cen, &passes, &p_low_hop, 10.0);
    let mut b_low = PathBuilder::new(Point3::new(10.0, 5.0, 10.0));
    descend(&mut b_low, &lvl_low, &a);
    assert_kept_hop_stops_at_margin(b_low.moves(), 11.0, 11.0, 10.0);

    // 3. push_helix after a KeepDown link where prior cut blocks the entry helix and find_clear_helix shifts XY.
    let p_hel = base_params(Entry3D::Helix, 3.0);
    let lvl_hel = kept_ctx(&cen, &passes, &p_hel, 10.0);
    let a_hel = ask(Entry3D::Helix, Point2::new(10.0, 5.0), &passes[0]);
    let mut b_hel = PathBuilder::new(Point3::new(8.0, 5.0, 10.0));
    for y in [4.3, 4.7, 5.3, 5.7] {
        b_hel.push(MoveKind::Rapid, Point3::new(8.0, y, 9.9), None);
        b_hel.push(MoveKind::Feed, Point3::new(12.0, y, 9.4), Some(400.0));
    }
    b_hel.push(MoveKind::Feed, Point3::new(10.0, 5.0, 10.0), Some(400.0));
    let n0 = b_hel.moves().len();
    descend(&mut b_hel, &lvl_hel, &a_hel);
    assert_kept_hop_stops_at_margin(&b_hel.moves()[n0..], 16.0, 12.0, 10.0);

    // 4. push_zig_at after a KeepDown link when the tool stands away from a.entry.
    let p_zig = base_params(Entry3D::Ramp, 3.0);
    let lvl_zig = kept_ctx(&cen, &passes, &p_zig, 10.0);
    let a_zig = ask(Entry3D::Ramp, Point2::new(10.0, 5.0), &passes[0]);
    let mut b_zig = PathBuilder::new(Point3::new(4.0, 5.0, 10.0));
    let pre = vec![Point2::new(10.0, 5.0), Point2::new(16.0, 5.0)];
    assert!(super::push_zig_at(&mut b_zig, &lvl_zig, &a_zig, (&pre, 1, 10.0), 3.0, false));
    assert_kept_hop_stops_at_margin(b_zig.moves(), 16.0, 12.0, 10.0);

    // 5. substituted_dive (Some and None arms) after a KeepDown link when standing away from destination.
    for spot in [Some(Point2::new(12.0, 5.0)), None] {
        let mut b_sub = PathBuilder::new(Point3::new(4.0, 5.0, 10.0));
        super::super::level_ctx::substituted_dive(&mut b_sub, &lvl, Point2::new(10.0, 5.0), spot, "test");
        for m in b_sub.moves() {
            if m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-6 {
                assert!(
                    m.to.z >= 12.0 - 1e-6,
                    "substituted_dive rapid to {:.3} fell below 12.0: {:?}",
                    m.to.z,
                    b_sub.moves()
                );
            }
        }
        assert!(
            b_sub.moves().iter().any(|m| m.kind == MoveKind::Plunge && (m.to.z - 9.3).abs() < 1e-6),
            "substituted_dive must feed down to 9.3: {:?}",
            b_sub.moves()
        );
    }
}
