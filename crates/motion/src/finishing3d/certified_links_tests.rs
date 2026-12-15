//! Unit tests for `certified_links`.

use super::*;
use crate::approach::DEFAULT_PLUNGE_HEIGHT;
use crate::finishing3d::{FinishPattern, GapLink};

fn plate(z: f64) -> Vec<Triangle> {
    let a = Point3::new(-20.0, -20.0, z);
    let b = Point3::new(20.0, -20.0, z);
    let c = Point3::new(20.0, 20.0, z);
    let d = Point3::new(-20.0, 20.0, z);
    vec![Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

fn params(retract_z: Option<f64>) -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: Some(2.0),
        tool_diameter: 6.0,
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: 47.0,
        retract_z,
        top_z: 14.0,
        bottom_z: 8.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

fn mv(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64), feed: Option<f64>) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(from.0, from.1, from.2),
        to: Point3::new(to.0, to.1, to.2),
        feed,
        arc: None,
        axis: None,
    }
}

#[test]
fn continuous_surface_break_stays_down_and_initial_plunge_uses_feed_height() {
    let facets = plate(8.0);
    let p = params(None);
    let raw = Toolpath {
        moves: vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 47.0), (-5.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (-5.0, 0.0, 47.0), (-5.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (-5.0, 0.0, 8.0), (0.0, 0.0, 8.0), Some(1500.0)),
            mv(MoveKind::Feed, (0.0, 0.0, 8.0), (0.0, 0.0, 47.0), Some(1500.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, 47.0), (2.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (2.0, 0.0, 47.0), (2.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (2.0, 0.0, 8.0), (5.0, 0.0, 8.0), Some(1500.0)),
            mv(MoveKind::Rapid, (5.0, 0.0, 8.0), (5.0, 0.0, 47.0), None),
        ],
        ..Default::default()
    };
    let cleared = |_q: Point2| Some(8.5);
    let stock = StockCeiling {
        cylinder_at: &cleared,
        swept_at: &|_a, _b| Some(8.5),
        ball_at: &cleared,
        raw_top_z: 22.0,
    };
    let out = certify_links(raw, &facets, &p, &stock, None, DEFAULT_PLUNGE_HEIGHT);
    assert_eq!(out.moves[0].to.z, 47.0);
    assert_eq!(out.moves[1].kind, MoveKind::Rapid);
    assert!((out.moves[1].to.z - 10.5).abs() < 1e-9);
    assert_eq!(out.moves[2].kind, MoveKind::Plunge);
    assert!((out.moves[2].from.z - 10.5).abs() < 1e-9);
    assert_eq!(
        out.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count(),
        1,
        "break between continuous runs links along surface"
    );
    assert!(
        !out.moves[3..out.moves.len() - 1]
            .iter()
            .any(|m| m.to.z > 9.0 + 1e-9),
        "no climb above surface link height: {:?}",
        out.moves
    );
}

#[test]
fn long_hop_uses_low_stock_plane_and_honors_explicit_retract() {
    let facets = plate(8.0);
    let raw = Toolpath {
        moves: vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 47.0), (-15.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (-15.0, 0.0, 47.0), (-15.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (-15.0, 0.0, 8.0), (-10.0, 0.0, 8.0), Some(1500.0)),
            mv(MoveKind::Feed, (-10.0, 0.0, 8.0), (-10.0, 0.0, 47.0), Some(1500.0)),
            mv(MoveKind::Rapid, (-10.0, 0.0, 47.0), (10.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (10.0, 0.0, 47.0), (10.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (10.0, 0.0, 8.0), (15.0, 0.0, 8.0), Some(1500.0)),
            mv(MoveKind::Rapid, (15.0, 0.0, 8.0), (15.0, 0.0, 47.0), None),
        ],
        ..Default::default()
    };
    let cap = |q: Point2| Some(if q.x.abs() < 3.0 { 16.0 } else { 8.5 });
    let stock = StockCeiling {
        cylinder_at: &cap,
        swept_at: &|a: Point2, b: Point2| Some(if a.x.min(b.x) < 3.0 && a.x.max(b.x) > -3.0 { 16.0 } else { 8.5 }),
        ball_at: &cap,
        raw_top_z: 22.0,
    };
    let auto = certify_links(raw.clone(), &facets, &params(None), &stock, None, DEFAULT_PLUNGE_HEIGHT);
    let hop_rapids: Vec<f64> = auto
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.from.x - m.to.x).abs() > 1.0 && m.from.x != 0.0)
        .map(|m| m.to.z)
        .collect();
    assert_eq!(hop_rapids, vec![17.0]);

    let explicit_raw = Toolpath {
        moves: raw
            .moves
            .into_iter()
            .enumerate()
            .map(|(idx, mut m)| {
                if (3..=5).contains(&idx) {
                    if m.from.z == 47.0 {
                        m.from.z = 15.0;
                    }
                    if m.to.z == 47.0 {
                        m.to.z = 15.0;
                    }
                }
                m
            })
            .collect(),
        ..Default::default()
    };
    let explicit = certify_links(
        explicit_raw,
        &facets,
        &params(Some(15.0)),
        &stock,
        None,
        DEFAULT_PLUNGE_HEIGHT,
    );
    let exp_rapids: Vec<f64> = explicit
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.from.x - m.to.x).abs() > 1.0 && m.from.x != 0.0)
        .map(|m| m.to.z)
        .collect();
    assert_eq!(exp_rapids, vec![15.0]);
}

#[test]
fn excluded_clip_region_keeps_internal_hop_as_rapid() {
    let facets = plate(8.0);
    let p = params(None);
    let raw = Toolpath {
        moves: vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 47.0), (-5.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (-5.0, 0.0, 47.0), (-5.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (-5.0, 0.0, 8.0), (-2.0, 0.0, 8.0), Some(1500.0)),
            mv(MoveKind::Feed, (-2.0, 0.0, 8.0), (-2.0, 0.0, 47.0), Some(1500.0)),
            mv(MoveKind::Rapid, (-2.0, 0.0, 47.0), (2.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (2.0, 0.0, 47.0), (2.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (2.0, 0.0, 8.0), (5.0, 0.0, 8.0), Some(1500.0)),
            mv(MoveKind::Rapid, (5.0, 0.0, 8.0), (5.0, 0.0, 47.0), None),
        ],
        ..Default::default()
    };
    let cleared = |_q: Point2| Some(8.5);
    let stock = StockCeiling {
        cylinder_at: &cleared,
        swept_at: &|_a, _b| Some(8.5),
        ball_at: &cleared,
        raw_top_z: 22.0,
    };
    let outer = vec![
        Point2::new(-20.0, -20.0),
        Point2::new(20.0, -20.0),
        Point2::new(20.0, 20.0),
        Point2::new(-20.0, 20.0),
    ];
    let island = vec![
        Point2::new(-1.0, -1.0),
        Point2::new(1.0, -1.0),
        Point2::new(1.0, 1.0),
        Point2::new(-1.0, 1.0),
    ];
    let outer_r = Region::new(vec![crate::geo2d::Loop::new(outer).expect("loop")]).expect("outer");
    let hole_r = Region::new(vec![crate::geo2d::Loop::new(island).expect("loop")]).expect("island");
    let allowed = outer_r.difference(&hole_r).expect("difference");
    let out = certify_links(raw, &facets, &p, &stock, Some(&allowed), DEFAULT_PLUNGE_HEIGHT);
    assert!(
        out.moves
            .iter()
            .any(|m| m.kind == MoveKind::Rapid && (m.from.x - (-2.0)).abs() < 1e-9 && (m.to.x - 2.0).abs() < 1e-9),
        "hop crossing excluded island must stay Rapid: {:?}",
        out.moves
    );
}

/// Review 6289838464: a hop is lowered only on the swept-footprint
/// ceiling. A clear cylinder at every point proves nothing when the swept
/// read has no proof (`None`): the hop keeps the clearance plane.
#[test]
fn a_hop_without_a_swept_proof_keeps_the_clearance_plane() {
    let facets = plate(8.0);
    let raw = Toolpath {
        moves: vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 47.0), (-15.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (-15.0, 0.0, 47.0), (-15.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (-15.0, 0.0, 8.0), (-10.0, 0.0, 8.0), Some(1500.0)),
            mv(MoveKind::Feed, (-10.0, 0.0, 8.0), (-10.0, 0.0, 47.0), Some(1500.0)),
            mv(MoveKind::Rapid, (-10.0, 0.0, 47.0), (10.0, 0.0, 47.0), None),
            mv(MoveKind::Plunge, (10.0, 0.0, 47.0), (10.0, 0.0, 8.0), Some(300.0)),
            mv(MoveKind::Feed, (10.0, 0.0, 8.0), (15.0, 0.0, 8.0), Some(1500.0)),
        ],
        ..Default::default()
    };
    let cleared = |_q: Point2| Some(8.5);
    let stock = StockCeiling {
        cylinder_at: &cleared,
        swept_at: &|_a, _b| None,
        ball_at: &cleared,
        raw_top_z: 22.0,
    };
    let out = certify_links(raw, &facets, &params(None), &stock, None, DEFAULT_PLUNGE_HEIGHT);
    let hop: Vec<f64> = out
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.from.x - m.to.x).abs() > 1.0 && m.from.x != 0.0)
        .map(|m| m.to.z)
        .collect();
    assert_eq!(hop, vec![47.0]);
}
