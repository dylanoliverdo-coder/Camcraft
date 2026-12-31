//! Unit pins for `stock_sim_carry_credits::insert_on_face` and
//! `stock_sim_insert_reach::reach_through_bores` (#9908).
//!
//! Provenance: synthetic setup transforms and two-ear fork geometry testing
//! upright, flipped, cross-Z, blind, and drill-filter boundaries; no vendor
//! material consulted.

use super::*;
use crate::cl::MoveKind;
use crate::commands::{AlignPartToSetup, CreateSetup, History, ImportModel};
use crate::geometry::{Mesh, cube};
use crate::setup_align::{AlignPreset, axis_quat};
use crate::world::new_world;

fn sample_bore() -> InsertBore {
    InsertBore { x: 0.0, y: 0.0, nominal: 1.5, major: 1.8354, top: 20.0, floor: 8.0 }
}

fn two_setups(align: Option<Location>, preset: Option<AlignPreset>) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 20.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if let Some(p) = preset {
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", p).expect("preset"));
    } else if let Some(loc) = align {
        h.execute(&world, AlignPartToSetup::new(&world, "Setup2", Some(loc)).expect("align"));
    }
    world
}

fn planned_op(name: &str, setup: Option<&str>, moves: Vec<Move>, insert_bores: Vec<(InsertBore, Option<f64>)>) -> Planned {
    Planned {
        name: name.to_owned(),
        moves,
        radius: 1.575,
        ball: false,
        cone: None,
        corner: None,
        setup: setup.map(str::to_owned),
        rotary: None,
        lathe: None,
        breaks: Vec::new(),
        walled: false,
        auto_edges: false,
        mark: None,
        electrode: None,
        drill: true,
        undercut: None,
        corner_reliefs: Vec::new(),
        insert_bores,
        tap_bores: Vec::new(),
    }
}

fn drill_move(x: f64, y: f64, top_z: f64, bot_z: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(x, y, top_z), Point3::new(x, y, bot_z), Some(100.0))
}

#[test]
fn blind_insert_bore_credits_only_entry_face_and_through_credits_both() {
    let world = two_setups(None, Some(AlignPreset::FlipX));
    let frame = Some("Setup2".to_owned());
    let scope = CreditScope { world: &world, ops: &[], spanned: true, frame: &frame, tol: 0.005 };
    let b = sample_bore();

    // After FlipX, Setup1's entry face is Setup2's underside (want_bot = true).
    assert!(insert_on_face(&scope, Some("Setup1"), true, &b, false).is_some(), "blind entry face credited");
    assert!(insert_on_face(&scope, Some("Setup1"), false, &b, false).is_none(), "blind opposite face denied");

    // A through bore opens in both faces after FlipX.
    let top = insert_on_face(&scope, Some("Setup1"), false, &b, true).expect("through exit face credited");
    let bot = insert_on_face(&scope, Some("Setup1"), true, &b, true).expect("through entry face credited");
    assert!(top.is_sane() && bot.is_sane());

    // In the bore's own setup (spanned), a blind bore credits top only, not bottom.
    let own = Some("Setup1".to_owned());
    let own_scope = CreditScope { world: &world, ops: &[], spanned: true, frame: &own, tol: 0.005 };
    assert!(insert_on_face(&own_scope, Some("Setup1"), false, &b, false).is_some());
    assert!(insert_on_face(&own_scope, Some("Setup1"), true, &b, false).is_none());

    // An inverted or non-finite bore is denied upfront on both faces.
    let inverted = InsertBore { top: 8.0, floor: 20.0, ..b };
    assert!(insert_on_face(&own_scope, Some("Setup1"), false, &inverted, true).is_none());
    assert!(insert_on_face(&own_scope, Some("Setup1"), true, &inverted, true).is_none());
    let non_finite = InsertBore { x: f64::NAN, ..b };
    assert!(insert_on_face(&own_scope, Some("Setup1"), false, &non_finite, true).is_none());

    // Unspanned single-setup bottom face is never credited.
    let unspanned = CreditScope { world: &world, ops: &[], spanned: false, frame: &own, tol: 0.005 };
    assert!(insert_on_face(&unspanned, Some("Setup1"), true, &b, true).is_none());
}

#[test]
fn insert_bore_rotated_across_z_keeps_model_verdict() {
    let q = axis_quat(0, 90.0).expect("90 deg about X");
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: q };
    let world = two_setups(Some(loc), None);
    let frame = Some("Setup2".to_owned());
    let scope = CreditScope { world: &world, ops: &[], spanned: true, frame: &frame, tol: 0.005 };
    let b = sample_bore();

    assert!(insert_on_face(&scope, Some("Setup1"), false, &b, true).is_none(), "cross-Z top denied");
    assert!(insert_on_face(&scope, Some("Setup1"), true, &b, true).is_none(), "cross-Z bottom denied");
}

#[test]
fn reach_through_bores_enforces_radius_axis_setup_blind_and_model_clearance() {
    // Upper ear z 12..20, gap z 5..12, lower ear z 0..5 (fork).
    let world = new_world();
    let mut h = History::default();
    let mut fork = cube(Point3::new(-10.0, -10.0, 12.0), Point3::new(10.0, 10.0, 20.0)).facets.to_vec();
    fork.extend_from_slice(&cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 5.0)).facets);
    h.execute(&world, ImportModel::from_mesh("fork", Mesh::from_facets(fork)));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));

    let bore = InsertBore { x: 0.0, y: 0.0, nominal: 1.5, major: 1.8354, top: 20.0, floor: 11.5 };
    let run = |drill_r: Option<f64>, xy: (f64, f64), bot_z: f64, drill_setup: &str, exit: Option<f64>| {
        let mut ops = vec![
            planned_op("Drill1", Some(drill_setup), vec![drill_move(xy.0, xy.1, 20.0, bot_z)], Vec::new()),
            planned_op("Thread1", Some("Setup1"), Vec::new(), vec![(bore, exit)]),
        ];
        reach_through_bores(&world, &mut ops, &[drill_r, None]);
        ops[1].insert_bores[0].0.floor
    };

    // Valid in-ring drill stopping in the clear air gap above the lower ear (z=9.0 > 5.0) extends floor.
    assert!((run(Some(1.575), (0.0, 0.0), 9.0, "Setup1", Some(12.0)) - 9.0).abs() < 1e-9);
    // Drill penetrating through the lower ear (z=-1.0) hits model material -> keeps thread floor 11.5.
    assert!((run(Some(1.575), (0.0, 0.0), -1.0, "Setup1", Some(12.0)) - 11.5).abs() < 1e-9);
    // Narrow drill (r=0.5 <= nominal 1.5) does not reach the ring -> keeps 11.5.
    assert!((run(Some(0.5), (0.0, 0.0), 9.0, "Setup1", Some(12.0)) - 11.5).abs() < 1e-9);
    // Wide drill (r=2.0 > major 1.8354) -> keeps 11.5.
    assert!((run(Some(2.0), (0.0, 0.0), 9.0, "Setup1", Some(12.0)) - 11.5).abs() < 1e-9);
    // Off-axis drill -> keeps 11.5.
    assert!((run(Some(1.575), (1.0, 0.0), 9.0, "Setup1", Some(12.0)) - 11.5).abs() < 1e-9);
    // Drill in another setup -> keeps 11.5.
    assert!((run(Some(1.575), (0.0, 0.0), 9.0, "Setup2", Some(12.0)) - 11.5).abs() < 1e-9);
    // Blind bore (exit = None) -> keeps 11.5.
    assert!((run(Some(1.575), (0.0, 0.0), 9.0, "Setup1", None) - 11.5).abs() < 1e-9);
    // Non-drill operation (drill_r = None) -> keeps 11.5.
    assert!((run(None, (0.0, 0.0), 9.0, "Setup1", Some(12.0)) - 11.5).abs() < 1e-9);

    // Rapid, arc, rotary, tilted, and post-thread drills never extend the floor.
    let run_move = |mv: Move| {
        let mut ops = vec![
            planned_op("Drill1", Some("Setup1"), vec![mv], Vec::new()),
            planned_op("Thread1", Some("Setup1"), Vec::new(), vec![(bore, Some(12.0))]),
        ];
        reach_through_bores(&world, &mut ops, &[Some(1.575), None]);
        ops[1].insert_bores[0].0.floor
    };
    let mut rapid = drill_move(0.0, 0.0, 20.0, 9.0);
    rapid.kind = MoveKind::Rapid;
    assert!((run_move(rapid) - 11.5).abs() < 1e-9, "rapid move denied");

    let mut arced = drill_move(0.0, 0.0, 20.0, 9.0);
    arced.arc = Some(ArcMove::xy(Point2::new(1.0, 0.0), true));
    assert!((run_move(arced) - 11.5).abs() < 1e-9, "arc move denied");

    let mut rotated = drill_move(0.0, 0.0, 20.0, 9.0);
    rotated.rotary = Some(15.0);
    assert!((run_move(rotated) - 11.5).abs() < 1e-9, "rotary move denied");

    let mut tilted = drill_move(0.0, 0.0, 20.0, 9.0);
    tilted.axis = Some([0.0, 0.6, 0.8]);
    assert!((run_move(tilted) - 11.5).abs() < 1e-9, "tilted move denied");

    // A drill appearing AFTER the thread op in program order never extends the floor.
    let mut late = vec![
        planned_op("Thread1", Some("Setup1"), Vec::new(), vec![(bore, Some(12.0))]),
        planned_op("LateDrill", Some("Setup1"), vec![drill_move(0.0, 0.0, 20.0, 9.0)], Vec::new()),
    ];
    reach_through_bores(&world, &mut late, &[None, Some(1.575)]);
    assert!((late[0].insert_bores[0].0.floor - 11.5).abs() < 1e-9, "post-thread drill denied");
}
