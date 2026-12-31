//! Centroid CNC12 / Acorn dry-run air-cut tests (#6316 Done means #3):
//! one dry-run program cutting in air above the stock (Z > 0) for each
//! supported operation type:
//!   Mill: face, contour, pocket, drill, peck, tap, bore (G85/G89).
//!   Lathe: face, profile, groove, thread (G32), axial drill (G83).
//!
//! Gate map (#6316): covers assets/posts/centroid-mill.cps,
//! assets/posts/centroid-lathe.cps, camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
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
    json!({ "name": "CENTROID LATHE", "spindleMax": 3000.0, "coolants": [{ "name": "Flood", "mCode": "M8" }] })
}
fn p(name: &str, value: Value) -> Record { Record::Param { name: name.into(), value } }
fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}
fn cyc(kind: CycleKind, xy: (f64, f64), r_z: f64, bottom_z: f64, peck: f64, dwell: f64, feed: f64) -> Record {
    Record::Cycle(CycleRec { kind, x: xy.0, y: xy.1, r_z, bottom_z, entry_z: 25.0, peck, dwell, first_move: 0, feed: Some(feed) })
}

fn assert_clean_air_cut(label: &str, cps: &str, mch: &Value, recs: &[Record]) -> String {
    let out = engine::run(cps, mch, &cnc::serialize(recs)).unwrap_or_else(|e| panic!("{label}: {e}"));
    assert!(out.warnings.is_empty(), "{label} warnings: {:?}", out.warnings);
    assert!(!out.program.contains('%'), "{label}: no %");
    assert!(!out.program.contains('('), "{label}: no () comments");
    for line in out.program.lines() {
        let code = line.split(';').next().unwrap_or("");
        for w in code.split_whitespace() {
            if let Some(z_str) = w.strip_prefix('Z')
                && let Ok(z) = z_str.parse::<f64>()
            {
                assert!(z >= 0.0, "{label}: air-cut Z must stay >= 0 (above stock): {line}");
            }
        }
    }
    out.program
}

#[test]
fn dry_run_mill_operations_cut_in_air_above_stock() {
    let cps = mill_cps();
    let mch = vmc_mch();
    // 1. Face (air cut at Z=20.)
    let face = vec![
        p("OperationName", json!("AirFace")), p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "FACEMILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, -10.0, 0.0, 30.0, None),
        mv(MoveKind::Feed, -10.0, 0.0, 20.0, Some(300.0)),
        mv(MoveKind::Feed, 50.0, 0.0, 20.0, Some(600.0)),
        mv(MoveKind::Rapid, 50.0, 0.0, 30.0, None),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("mill face", &cps, &mch, &face).contains("G01 X50. Y0. Z20. F600."));

    // 2. Contour (air cut square at Z=20.)
    let contour = vec![
        p("OperationName", json!("AirContour")), p("SpindleSpeed", json!(5000.0)),
        Record::Tool { number: 2, name: "ENDMILL 10".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 30.0, None),
        mv(MoveKind::Feed, 0.0, 0.0, 20.0, Some(300.0)),
        mv(MoveKind::Feed, 30.0, 0.0, 20.0, Some(500.0)),
        mv(MoveKind::Feed, 30.0, 30.0, 20.0, Some(500.0)),
        mv(MoveKind::Feed, 0.0, 30.0, 20.0, Some(500.0)),
        mv(MoveKind::Feed, 0.0, 0.0, 20.0, Some(500.0)),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("mill contour", &cps, &mch, &contour).contains("X30. Y30. Z20."));

    // 3. Pocket (air cut spiral at Z=20.)
    let pocket = vec![
        p("OperationName", json!("AirPocket")), p("SpindleSpeed", json!(5000.0)),
        Record::Tool { number: 2, name: "ENDMILL 10".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 15.0, 15.0, 30.0, None),
        mv(MoveKind::Feed, 15.0, 15.0, 20.0, Some(250.0)),
        mv(MoveKind::Feed, 25.0, 15.0, 20.0, Some(450.0)),
        mv(MoveKind::Feed, 25.0, 25.0, 20.0, Some(450.0)),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("mill pocket", &cps, &mch, &pocket).contains("X25. Y25. Z20."));

    // 4. Drill (air cut Z=25. -> Z=15.)
    let drill = vec![
        p("OperationName", json!("AirDrill")), p("SpindleSpeed", json!(2000.0)),
        Record::Tool { number: 3, name: "DRILL 6".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 30.0, None),
        cyc(CycleKind::Drill, (10.0, 10.0), 25.0, 15.0, 0.0, 0.0, 180.0),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("mill drill", &cps, &mch, &drill).contains("G99 G81 X10. Y10. Z15. R25. F180."));

    // 5. Peck (air cut G83 Z=25. -> Z=15., Q=3.)
    let peck = vec![
        p("OperationName", json!("AirPeck")), p("SpindleSpeed", json!(2000.0)),
        Record::Tool { number: 3, name: "DRILL 6".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 30.0, None),
        cyc(CycleKind::Deep, (10.0, 10.0), 25.0, 15.0, 3.0, 0.0, 150.0),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("mill peck", &cps, &mch, &peck).contains("G99 G83 X10. Y10. Z15. R25. Q3. F150."));

    // 6. Tap (air cut G84 Z=25. -> Z=15.)
    let tap = vec![
        p("OperationName", json!("AirTap")), p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 4, name: "TAP M6".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 30.0, None),
        cyc(CycleKind::Tap, (10.0, 10.0), 25.0, 15.0, 0.0, 0.0, 500.0),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("mill tap", &cps, &mch, &tap).contains("G99 G84 X10. Y10. Z15. R25. Q1. F500."));

    // 7. Bore (feed-out G85 air cut Z=25. -> Z=15.)
    let bore = vec![
        p("OperationName", json!("AirBore")), p("SpindleSpeed", json!(1200.0)),
        Record::Tool { number: 5, name: "REAM 10".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 30.0, None),
        cyc(CycleKind::Ream, (10.0, 10.0), 25.0, 15.0, 0.0, 0.0, 120.0),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("mill bore", &cps, &mch, &bore).contains("G99 G85 X10. Y10. Z15. R25. F120."));
}

#[test]
fn dry_run_lathe_operations_cut_in_air_above_stock() {
    let cps = lathe_cps();
    let mch = lathe_mch();
    // 1. Lathe face (air cut at Z=20.)
    let face = vec![
        p("OperationName", json!("AirLatheFace")), p("SpindleSpeed", json!(1000.0)),
        Record::Tool { number: 1, name: "FACE".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 25.0, 0.0, 22.0, None),
        mv(MoveKind::Feed, 0.0, 0.0, 20.0, Some(150.0)),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("lathe face", &cps, &mch, &face).contains("G01 X0. Z20. F0.15"));

    // 2. Lathe profile (air cut Z=25. -> Z=10.)
    let profile = vec![
        p("OperationName", json!("AirLatheProfile")), p("SpindleSpeed", json!(1200.0)),
        Record::Tool { number: 2, name: "TURN".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, 25.0, None),
        mv(MoveKind::Feed, 20.0, 0.0, 10.0, Some(180.0)),
        mv(MoveKind::Feed, 25.0, 0.0, 10.0, Some(180.0)),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("lathe profile", &cps, &mch, &profile).contains("G01 X40. Z10. F0.15"));

    // 3. Lathe groove (air cut plunge at Z=15.)
    let groove = vec![
        p("OperationName", json!("AirLatheGroove")), p("SpindleSpeed", json!(800.0)),
        Record::Tool { number: 3, name: "GROOVE".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 22.0, 0.0, 15.0, None),
        mv(MoveKind::Feed, 18.0, 0.0, 15.0, Some(64.0)),
        mv(MoveKind::Rapid, 22.0, 0.0, 15.0, None),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("lathe groove", &cps, &mch, &groove).contains("G01 X36. Z15. F0.08"));

    // 4. Lathe thread (air cut G32 pass Z=25. -> Z=24.)
    let thread = vec![
        p("OperationName", json!("AirLatheThread")), p("SpindleSpeed", json!(600.0)),
        Record::Tool { number: 4, name: "THREAD".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 15.0, 0.0, 25.0, None),
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: -15.0, y: 0.0, z: 24.0, feed: Some(1200.0),
            center: Some((0.0, 0.0)), ccw: false, plane: ArcPlane::Xy, abc: None,
        }),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("lathe thread", &cps, &mch, &thread).contains("G32 Z24. F2."));

    // 5. Lathe axial drill (air cut G83 Z=25. -> Z=15., Q=3.)
    let drill = vec![
        p("OperationName", json!("AirLatheDrill")), p("SpindleSpeed", json!(900.0)),
        Record::Tool { number: 5, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 28.0, None),
        cyc(CycleKind::Deep, (0.0, 0.0), 25.0, 15.0, 3.0, 0.0, 90.0),
        Record::Section { begin: false },
    ];
    assert!(assert_clean_air_cut("lathe axial drill", &cps, &mch, &drill).contains("G83 X0. Z15. R25. Q3. F0.1"));
}
