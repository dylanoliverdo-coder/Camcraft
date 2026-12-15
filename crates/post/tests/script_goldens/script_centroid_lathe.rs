//! The `centroid-lathe.cps` script suite (#6316): recorded edge-case streams
//! and Centroid CNC12 / Acorn lathe dialect pins.
//!
//! Provenance: clean-room tests against Centroid CNC12 Lathe G and M Codes
//! citations in #6316.
//!
//! Gate map (#6316): covers assets/posts/centroid-lathe.cps,
//! camcraft_post::post::engine, camcraft_post::post::machine_installation.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CompSide, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

post_suite!("centroid-lathe.cps");

fn lathe_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-lathe.cps")).expect("read centroid-lathe.cps")
}

fn lathe_mch() -> Value {
    json!({ "name": "CENTROID LATHE", "spindleMax": 3000.0, "coolants": [{ "name": "Flood", "mCode": "M8" }] })
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xz, abc: None })
}

fn arc(x: f64, y: f64, z: f64, feed: f64, center: (f64, f64), ccw: bool, plane: ArcPlane) -> Record {
    Record::Move(MoveRec { kind: MoveKind::Feed, x, y, z, feed: Some(feed), center: Some(center), ccw, plane, abc: None })
}

fn cyc(kind: CycleKind, z: f64, r_z: f64, peck: f64, feed: f64) -> Record {
    Record::Cycle(CycleRec { kind, x: 0.0, y: 0.0, r_z, bottom_z: z, entry_z: 0.0, peck, dwell: 0.0, first_move: 1, feed: Some(feed) })
}

fn run_lathe(recs: &[Record], mch: &Value, opts: &Value) -> engine::PostOutput {
    engine::run_with(&lathe_cps(), mch, &cnc::serialize(recs), opts).expect("centroid-lathe runs")
}

#[test]
fn lathe_frame_t_separate_from_m_css_g50_g96_g97_and_end() {
    let recs = vec![
        p("OperationName", json!("FaceCSS")),
        p("WorkOffset", json!(1)),
        p("SurfaceSpeed", json!(150.0)),
        p("MaxSpindleSpeed", json!(2500.0)),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 1, name: "CNMG".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None),
        mv(MoveKind::Feed, 0.0, 0.0, 0.0, Some(200.0)),
        Record::Section { begin: false },
    ];
    let out = run_lathe(&recs, &lathe_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(!out.program.contains('%'), "no %:\n{}", out.program);
    assert!(!out.program.contains('(') && !out.program.contains(')'), "no () comments:\n{}", out.program);
    assert!(out.program.contains("G21 G18 G40 G80 G99"), "preamble:\n{}", out.program);
    assert!(out.program.contains("G50 S2500"), "G50 S clamp:\n{}", out.program);
    assert!(out.program.contains("G96 S150"), "G96 S css:\n{}", out.program);
    assert!(out.program.contains("G97"), "G97 cancel at section end:\n{}", out.program);
    assert!(out.program.contains("X40. Z2."), "diameter X:\n{}", out.program);
    for line in out.program.lines() {
        let code = line.split(';').next().unwrap_or("");
        let words: Vec<&str> = code.split_whitespace().collect();
        let m_count = words.iter().filter(|w| w.starts_with('M')).count();
        assert!(m_count <= 1, "one M per line: {line}");
        let has_t = words.iter().any(|w| w.starts_with('T'));
        assert!(!(has_t && m_count > 0), "T cannot share line with M: {line}");
    }
    let tail: Vec<&str> = out.program.lines().rev().take(3).collect();
    assert_eq!(tail, vec!["M30", "M09", "M05"], "end M05/M09/M30:\n{}", out.program);
}

#[test]
fn lathe_arcs_radius_unit_i_and_180_deg_split() {
    let recs = vec![
        p("OperationName", json!("LatheArcs")),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 1, name: "FIN".into() },
        Record::Section { begin: true },
        // Start at radius 10 (X20.), Z=0; 90-deg CCW arc to radius 20 (X40.), Z=-10 with center (r=10, z=-10) -> I=0, K=-10
        mv(MoveKind::Rapid, 10.0, 0.0, 0.0, None),
        arc(20.0, 0.0, -10.0, 100.0, (10.0, -10.0), true, ArcPlane::Xz),
        // Start at radius 20, Z=-10; 270-deg CCW arc about center (r=10, z=-10) -> must split into TWO <=180 arcs
        arc(10.0, 0.0, 0.0, 100.0, (10.0, -10.0), true, ArcPlane::Xz),
        Record::Section { begin: false },
    ];
    let out = run_lathe(&recs, &lathe_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G03 X40. Z-10. I0. K-10. F0.1"), "radius-unit I:\n{}", out.program);
    let g03_count = out.program.lines().filter(|l| l.starts_with("G03 ")).count();
    assert_eq!(g03_count, 3, "90-deg G03 + 270-deg G03 split into two <=180-deg G03 arcs:\n{}", out.program);
}

#[test]
fn lathe_canned_cycles_g83_g84_rh_and_lh_m29_p1_and_g85() {
    let drill_recs = vec![
        p("OperationName", json!("AxialDrill")),
        p("SpindleSpeed", json!(800.0)),
        Record::Tool { number: 3, name: "DRILL 8".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        cyc(CycleKind::Deep, -20.0, 2.0, 4.0, 80.0),
        Record::Section { begin: false },
    ];
    let drill = run_lathe(&drill_recs, &lathe_mch(), &Value::Null);
    assert!(drill.warnings.is_empty(), "{:?}", drill.warnings);
    assert!(drill.program.contains("G83 X0. Z-20. R2. Q4. F0.1"), "lathe G83:\n{}", drill.program);

    let rh_recs = vec![
        p("OperationName", json!("TapRH")),
        p("SpindleSpeed", json!(400.0)),
        Record::Tool { number: 4, name: "TAP RH".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        cyc(CycleKind::Tap, -12.0, 2.0, 0.0, 400.0),
        Record::Section { begin: false },
    ];
    let rh = run_lathe(&rh_recs, &lathe_mch(), &Value::Null);
    assert!(rh.warnings.is_empty(), "{:?}", rh.warnings);
    assert!(rh.program.contains("G84 X0. Z-12. R2. Q1. F1."), "lathe G84 RH:\n{}", rh.program);

    let lh_recs = vec![
        p("OperationName", json!("TapLH")),
        p("TapHand", json!("left")),
        p("SpindleSpeed", json!(400.0)),
        Record::Tool { number: 5, name: "TAP LH".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        cyc(CycleKind::Tap, -12.0, 2.0, 0.0, 400.0),
        Record::Section { begin: false },
    ];
    let lh = run_lathe(&lh_recs, &lathe_mch(), &Value::Null);
    assert!(lh.warnings.is_empty(), "{:?}", lh.warnings);
    assert!(lh.program.contains("M29 P1\nG84 X0. Z-12. R2. Q1. F1."), "lathe G84 LH M29 P1:\n{}", lh.program);

    let bore_recs = vec![
        p("OperationName", json!("AxialBore")),
        p("SpindleSpeed", json!(600.0)),
        Record::Tool { number: 6, name: "BORE".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        cyc(CycleKind::Ream, -15.0, 2.0, 0.0, 60.0),
        Record::Section { begin: false },
    ];
    let bore = run_lathe(&bore_recs, &lathe_mch(), &Value::Null);
    assert!(bore.warnings.is_empty(), "{:?}", bore.warnings);
    assert!(bore.program.contains("G85 X0. Z-15. R2. F0.1"), "lathe G85:\n{}", bore.program);
}

#[test]
fn lathe_nose_comp_resets_in_preamble_after_g40() {
    let recs = vec![
        p("OperationName", json!("NoseComp")),
        p("SpindleSpeed", json!(1200.0)),
        Record::Tool { number: 2, name: "FIN".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 15.0, 0.0, 2.0, None),
        Record::Comp { side: Some(CompSide::Right), radius_mm: 0.4, wear: false },
        mv(MoveKind::Feed, 10.0, 0.0, 0.0, Some(120.0)),
        mv(MoveKind::Feed, 10.0, 0.0, -15.0, Some(120.0)),
        Record::Comp { side: None, radius_mm: 0.0, wear: false },
        mv(MoveKind::Feed, 15.0, 0.0, -15.0, Some(120.0)),
        Record::Section { begin: false },
    ];
    let out = run_lathe(&recs, &lathe_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G01 G42 X20. Z0. F0.1"), "G42 engage:\n{}", out.program);
    assert!(out.program.contains("G01 G40 X30. Z-15. F0.1"), "G40 cancel:\n{}", out.program);
}

#[test]
fn lathe_units_g20_and_extended_wcs_g54_p1() {
    let mut mch = lathe_mch();
    mch["controller"] = json!({ "work_offset_max": 18 });
    let recs = vec![
        p("OperationName", json!("InchExt")),
        p("WorkOffset", json!(7)),
        p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 12.7, 0.0, 25.4, None),
        mv(MoveKind::Feed, 12.7, 0.0, 0.0, Some(127.0)),
        Record::Section { begin: false },
    ];
    let out = run_lathe(&recs, &mch, &json!({ "Units": "inch" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G20 G18 G40 G80 G99"), "G20:\n{}", out.program);
    assert!(out.program.contains("G54 P1"), "G54 P1:\n{}", out.program);
    assert!(out.program.contains("X1. Z1."), "diameter 25.4 mm = 1. in:\n{}", out.program);
}
