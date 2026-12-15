//! Centroid CNC12 / Acorn refusal tests (#6316): one test for every refusal
//! in #6316 plus safety-floor checks (tapping under CSS G96, deferred G76).
//!
//! Gate map (#6316): covers assets/posts/centroid-mill.cps,
//! assets/posts/centroid-lathe.cps, camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use camcraft_post::post::js::ProgramId;
use serde_json::{json, Value};

fn mill_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps")).expect("mill cps")
}
fn lathe_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-lathe.cps")).expect("lathe cps")
}
fn vmc_mch() -> Value {
    serde_json::from_str(&std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).unwrap()).unwrap()
}
fn lathe_mch() -> Value {
    json!({ "name": "LATHE", "spindleMax": 3000.0, "coolants": [{ "name": "Flood", "mCode": "M8" }] })
}
fn p(name: &str, value: Value) -> Record { Record::Param { name: name.into(), value } }
fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

#[test]
fn refusal_01_full_circle_with_r() {
    let recs = vec![
        p("OperationName", json!("FullR")),
        p("SpindleSpeed", json!(5000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 10.0, y: 0.0, z: 5.0, feed: Some(400.0),
            center: Some((0.0, 0.0)), ccw: true, plane: ArcPlane::Xy, abc: None,
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run_with(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs), &json!({ "useRadiusArcs": true })).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("full-circle arc with R")), "{:?}", out.warnings);
}

#[test]
fn refusal_02_lathe_arc_over_180_when_not_split() {
    let recs = vec![
        p("OperationName", json!("BigArc")),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, -10.0, None),
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 10.0, y: 0.0, z: 0.0, feed: Some(100.0),
            center: Some((10.0, -10.0)), ccw: true, plane: ArcPlane::Xz, abc: None,
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run_with(&lathe_cps(), &lathe_mch(), &cnc::serialize(&recs), &json!({ "splitArcsAbove180": false })).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("180 degrees")), "{:?}", out.warnings);
}

#[test]
fn refusal_03_mill_bore_g86_not_in_cnc12_cycle_list() {
    let recs = vec![
        p("OperationName", json!("Bore86")),
        p("SpindleSpeed", json!(1500.0)),
        Record::Tool { number: 1, name: "BORING".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Bore, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(100.0),
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("G86/G87/G88")), "{:?}", out.warnings);
}

#[test]
fn refusal_04_g76_fine_bore_without_spindle_orientation() {
    let recs = vec![
        p("OperationName", json!("FineBoreNoOrient")),
        p("SpindleSpeed", json!(1200.0)),
        Record::Tool { number: 1, name: "BORING".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::FineBore, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(100.0),
        }),
        mv(MoveKind::Feed, 10.0, 10.0, -10.0, Some(100.0)),
        mv(MoveKind::Rapid, 10.0, 10.5, -10.0, None),
        mv(MoveKind::Rapid, 10.0, 10.5, 2.0, None),
        Record::Section { begin: false },
    ];
    let out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("spindle orientation")), "{:?}", out.warnings);
}

#[test]
fn refusal_05_rigid_tapping_when_machine_says_false() {
    let mut mch = vmc_mch();
    mch["rigidTapping"] = json!(false);
    let recs = vec![
        p("OperationName", json!("NoRigidTap")),
        p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 1, name: "TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Tap, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(500.0),
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run(&mill_cps(), &mch, &cnc::serialize(&recs)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("rigid_tapping: false")), "{:?}", out.warnings);
}

#[test]
fn refusal_06_wcs_above_6_without_option_and_above_18() {
    let make = |wcs: u32| vec![
        p("OperationName", json!("WcsRefuse")),
        p("WorkOffset", json!(wcs)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        Record::Section { begin: false },
    ];
    let r7 = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&make(7))).unwrap();
    assert!(r7.warnings.iter().any(|w| w.contains("extended WCS option")), "{:?}", r7.warnings);
    let r19 = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&make(19))).unwrap();
    assert!(r19.warnings.iter().any(|w| w.contains("work offsets 1-18")), "{:?}", r19.warnings);
}

#[test]
fn refusal_07_through_tool_coolant() {
    let recs = vec![
        p("OperationName", json!("TSC")),
        p("Coolant", json!("through-tool")),
        p("SpindleSpeed", json!(2000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        Record::Section { begin: false },
    ];
    let m_out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(m_out.warnings.iter().any(|w| w.contains("through-tool coolant")), "{:?}", m_out.warnings);
    let l_out = engine::run(&lathe_cps(), &lathe_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(l_out.warnings.iter().any(|w| w.contains("through-tool coolant")), "{:?}", l_out.warnings);
}

#[test]
fn refusal_08_feed_per_rev_on_mill() {
    let recs = vec![
        p("OperationName", json!("FprMill")),
        p("FeedMode", json!("per-rev")),
        p("SpindleSpeed", json!(2000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        mv(MoveKind::Feed, 10.0, 0.0, 10.0, Some(200.0)),
        Record::Section { begin: false },
    ];
    let out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("feed per revolution")), "{:?}", out.warnings);
}

#[test]
fn refusal_09_rotary_tilted_multi_axis_on_mill() {
    let recs = vec![
        p("OperationName", json!("RotMill")),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 0.0, y: 0.0, z: 10.0, feed: None,
            center: None, ccw: false, plane: ArcPlane::Xy, abc: Some([45.0, 0.0, 0.0]),
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("rotary, tilted, or simultaneous")), "{:?}", out.warnings);
}

#[test]
fn refusal_10_live_tooling_on_lathe() {
    let recs = vec![
        p("OperationName", json!("LiveTool")),
        p("LiveTool", json!("radial")),
        p("SpindleSpeed", json!(2000.0)),
        Record::Tool { number: 1, name: "ENDMILL".into() },
        Record::Section { begin: true },
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 10.0, y: 0.0, z: 5.0, feed: None,
            center: None, ccw: false, plane: ArcPlane::Xz, abc: Some([0.0, 0.0, 90.0]),
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run(&lathe_cps(), &lathe_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(!out.warnings.is_empty(), "live tooling must be refused");
}

#[test]
fn refusal_11_program_number_9100_to_9999() {
    let recs = vec![
        p("OperationName", json!("BadO")),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        Record::Section { begin: false },
    ];
    let id = ProgramId { number: 9100, numbered: true, comment: "SUB".into(), notes: Vec::new() };
    let m_out = engine::run_program_with(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs), &Value::Null, &id).unwrap();
    assert!(m_out.warnings.iter().any(|w| w.contains("O9100-O9999")), "{:?}", m_out.warnings);
    let l_out = engine::run_program_with(&lathe_cps(), &lathe_mch(), &cnc::serialize(&recs), &Value::Null, &id).unwrap();
    assert!(l_out.warnings.iter().any(|w| w.contains("O9100-O9999")), "{:?}", l_out.warnings);
}

#[test]
fn safety_floor_lathe_tapping_under_css_g96_refused() {
    let recs = vec![
        p("OperationName", json!("TapCSS")),
        p("SurfaceSpeed", json!(100.0)),
        p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 4, name: "TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Tap, x: 0.0, y: 0.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(500.0),
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run(&lathe_cps(), &lathe_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("tapping (G84) under constant surface speed")), "{:?}", out.warnings);
}

#[test]
fn safety_floor_lathe_refuses_cut_with_spindle_stopped() {
    let recs = vec![
        p("OperationName", json!("NoSpindleLathe")),
        Record::Tool { number: 1, name: "TURN".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 2.0, None),
        mv(MoveKind::Feed, 10.0, 0.0, -5.0, Some(100.0)),
        Record::Section { begin: false },
    ];
    let out = engine::run(&lathe_cps(), &lathe_mch(), &cnc::serialize(&recs)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("spindle stopped")), "{:?}", out.warnings);
}

#[test]
fn safety_floor_mill_g83_and_g73_require_positive_q() {
    for (label, kind) in [("G83", CycleKind::Deep), ("G73", CycleKind::Peck)] {
        let recs = vec![
            p("OperationName", json!(label)),
            p("SpindleSpeed", json!(2000.0)),
            Record::Tool { number: 2, name: "DRILL".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
            Record::Cycle(CycleRec {
                kind, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -15.0,
                entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(150.0),
            }),
            Record::Section { begin: false },
        ];
        let out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs)).unwrap();
        assert!(
            out.warnings.iter().any(|w| w.contains("positive peck depth Q")),
            "{label} without Q must refuse: {:?}",
            out.warnings
        );
    }
}
