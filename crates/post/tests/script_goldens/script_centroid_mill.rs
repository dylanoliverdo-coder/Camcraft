//! The `centroid-mill.cps` script suite (#6316): recorded edge-case streams
//! and Centroid CNC12 / Acorn mill dialect pins.
//!
//! Provenance: clean-room tests against Centroid CNC12 Mill Operator's Manual
//! citations in #6316.
//!
//! Gate map (#6316): covers assets/posts/centroid-mill.cps,
//! camcraft_post::post::engine, camcraft_post::post::machine_installation.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CompSide, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use camcraft_post::post::js::ProgramId;
use serde_json::{json, Value};

post_suite!("centroid-mill.cps");

fn mill_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps")).expect("read centroid-mill.cps")
}

fn vmc_mch() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("read 3axis-vmc.mch"),
    )
    .expect("parse 3axis-vmc.mch")
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn arc(x: f64, y: f64, z: f64, feed: f64, center: (f64, f64), ccw: bool, plane: ArcPlane) -> Record {
    Record::Move(MoveRec { kind: MoveKind::Feed, x, y, z, feed: Some(feed), center: Some(center), ccw, plane, abc: None })
}

fn cyc(kind: CycleKind, xy: (f64, f64), r_z: f64, bottom_z: f64, peck: f64, dwell: f64, feed: f64) -> Record {
    Record::Cycle(CycleRec { kind, x: xy.0, y: xy.1, r_z, bottom_z, entry_z: 0.0, peck, dwell, first_move: 0, feed: Some(feed) })
}

fn run_mill(recs: &[Record], mch: &Value, opts: &Value) -> engine::PostOutput {
    engine::run_with(&mill_cps(), mch, &cnc::serialize(recs), opts).expect("centroid-mill runs")
}

#[test]
fn mill_program_frame_comments_units_m_per_line_and_end() {
    let recs = vec![
        p("OperationName", json!("FrameCheck")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(6000.0)),
        Record::Tool { number: 1, name: "FLAT 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 20.0, None),
        mv(MoveKind::Feed, 10.0, 0.0, 20.0, Some(500.0)),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &vmc_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "unexpected warnings: {:?}", out.warnings);
    assert!(!out.program.contains('%'), "no % line:\n{}", out.program);
    assert!(!out.program.contains('(') && !out.program.contains(')'), "no () comments:\n{}", out.program);
    assert!(out.program.lines().any(|l| l.starts_with("; ")), "semicolon comment:\n{}", out.program);
    assert!(!out.program.lines().any(|l| l.starts_with('O')), "no default O word:\n{}", out.program);
    let first_code = out.program.lines().find(|l| !l.trim().is_empty() && !l.starts_with(';')).unwrap();
    assert!(first_code.contains("G21"), "G21 in first code line: {first_code}");
    for line in out.program.lines() {
        let code = line.split(';').next().unwrap_or("");
        let m_count = code.split_whitespace().filter(|w| w.starts_with('M')).count();
        assert!(m_count <= 1, "at most one M-function per line: {line}");
        assert!(line.len() <= 80, "line under 80 chars: {line}");
    }
    let tail: Vec<&str> = out.program.lines().rev().take(3).collect();
    assert_eq!(tail, vec!["M30", "M09", "M05"], "program ends with M05, M09, M30:\n{}", out.program);
}

#[test]
fn mill_units_g20_and_g21_and_wcs_g54_to_g59_and_g54_p1() {
    let base = |wcs: u32| vec![
        p("OperationName", json!("Wcs")),
        p("WorkOffset", json!(wcs)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 25.4, 0.0, 25.4, None),
        mv(MoveKind::Feed, 50.8, 0.0, 25.4, Some(254.0)),
        Record::Section { begin: false },
    ];
    let inch = run_mill(&base(6), &vmc_mch(), &json!({ "Units": "inch" }));
    assert!(inch.warnings.is_empty(), "{:?}", inch.warnings);
    assert!(inch.program.contains("G20"), "G20 expected:\n{}", inch.program);
    assert!(inch.program.contains("G59"), "G59 expected:\n{}", inch.program);
    assert!(inch.program.contains("X1."), "25.4 mm = 1. in:\n{}", inch.program);

    let mut ext_mch = vmc_mch();
    ext_mch["controller"] = json!({ "work_offset_max": 18 });
    let ext = run_mill(&base(7), &ext_mch, &Value::Null);
    assert!(ext.warnings.is_empty(), "{:?}", ext.warnings);
    assert!(ext.program.contains("G54 P1"), "offset 7 -> G54 P1:\n{}", ext.program);
}

#[test]
fn mill_rapid_z_order_splits_up_and_down() {
    let recs = vec![
        p("OperationName", json!("RapidZ")),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        // Rapid UP in Z and move XY -> Z must move FIRST
        mv(MoveKind::Rapid, 20.0, 30.0, 25.0, None),
        // Rapid DOWN in Z and move XY -> XY must move FIRST
        mv(MoveKind::Rapid, 40.0, 50.0, 5.0, None),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &vmc_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let rapids: Vec<&str> = out.program.lines().filter(|l| l.starts_with("G00 ")).collect();
    // Initial after M06: XY then Z; then UP: Z25. before X20. Y30.; then DOWN: X40. Y50. before Z5.
    let i_z25 = rapids.iter().position(|l| *l == "G00 Z25.").expect("G00 Z25.");
    let i_xy20 = rapids.iter().position(|l| *l == "G00 X20. Y30.").expect("G00 X20. Y30.");
    assert!(i_z25 < i_xy20, "rapid up moves Z first:\n{rapids:?}");
    let i_xy40 = rapids.iter().position(|l| *l == "G00 X40. Y50.").expect("G00 X40. Y50.");
    let i_z5 = rapids.iter().position(|l| *l == "G00 Z5.").expect("G00 Z5.");
    assert!(i_xy40 < i_z5, "rapid down moves XY first:\n{rapids:?}");
}

#[test]
fn mill_tool_change_separate_lines_g43_h_and_g41_d() {
    let recs = vec![
        p("OperationName", json!("Comp")),
        p("SpindleSpeed", json!(5000.0)),
        Record::Tool { number: 3, name: "ENDMILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        Record::Comp { side: Some(CompSide::Left), radius_mm: 3.0, wear: false },
        mv(MoveKind::Feed, 10.0, 0.0, 10.0, Some(400.0)),
        mv(MoveKind::Feed, 10.0, 20.0, 10.0, Some(400.0)),
        Record::Comp { side: None, radius_mm: 0.0, wear: false },
        mv(MoveKind::Feed, 0.0, 20.0, 10.0, Some(400.0)),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &vmc_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    let t_idx = lines.iter().position(|l| *l == "T3").expect("T3 on own line");
    assert_eq!(lines.get(t_idx + 1), Some(&"M06"), "M06 on next line");
    assert!(lines.contains(&"G43 H3"), "G43 H3 expected:\n{}", out.program);
    assert!(out.program.contains("G41 D3"), "G41 D3 expected:\n{}", out.program);
    assert!(out.program.contains("G40"), "G40 expected:\n{}", out.program);
}

#[test]
fn mill_arcs_all_planes_full_circle_and_helix() {
    let recs = vec![
        p("OperationName", json!("Arcs")),
        p("SpindleSpeed", json!(6000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        // Full 360 circle in XY
        arc(10.0, 0.0, 5.0, 500.0, (0.0, 0.0), true, ArcPlane::Xy),
        // Helix in XY
        arc(-10.0, 0.0, 3.0, 500.0, (0.0, 0.0), false, ArcPlane::Xy),
        // XZ plane (G18)
        arc(0.0, 0.0, 13.0, 400.0, (0.0, 3.0), false, ArcPlane::Xz),
        // YZ plane (G19)
        arc(0.0, 10.0, 3.0, 400.0, (0.0, 3.0), true, ArcPlane::Yz),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &vmc_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G03 X10. Y0. Z5. I-10. J0. F500."), "full circle:\n{}", out.program);
    assert!(out.program.contains("G02 X-10. Y0. Z3. I-10. J0."), "helix:\n{}", out.program);
    assert!(out.program.contains("G18\nG02 X0. Y0. Z13. I10. K0."), "G18 XZ arc:\n{}", out.program);
    assert!(out.program.contains("G19\nG03 X0. Y10. Z3. J0. K-10."), "G19 YZ arc:\n{}", out.program);
}

#[test]
fn mill_canned_cycles_g81_g82_g73_g83_g84_g74_g85_g89_g76_g98_g99() {
    // G81, G82, G73, G83 without L, G83 with L, G85, G89
    let recs = vec![
        p("OperationName", json!("Cycles")),
        p("SpindleSpeed", json!(2000.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        cyc(CycleKind::Drill, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 200.0),
        cyc(CycleKind::Drill, (20.0, 10.0), 2.0, -10.0, 0.0, 0.0, 200.0),
        cyc(CycleKind::Drill, (30.0, 10.0), 2.0, -10.0, 0.0, 0.5, 200.0),
        cyc(CycleKind::Peck, (40.0, 10.0), 2.0, -15.0, 3.0, 0.0, 180.0),
        cyc(CycleKind::Deep, (50.0, 10.0), 2.0, -20.0, 4.0, 0.0, 150.0),
        cyc(CycleKind::Deep, (60.0, 10.0), 2.0, -20.0, 4.0, 0.5, 150.0),
        cyc(CycleKind::Ream, (70.0, 10.0), 2.0, -12.0, 0.0, 0.0, 120.0),
        cyc(CycleKind::BackBore, (80.0, 10.0), 2.0, -12.0, 0.0, 0.25, 120.0),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &vmc_mch(), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G99 G81 X10. Y10. Z-10. R2. F200."), "G81:\n{}", out.program);
    assert!(out.program.contains("\nX20. Y10.\n"), "hole 2 XY:\n{}", out.program);
    assert!(out.program.contains("G99 G82 X30. Y10. Z-10. R2. P0.5 F200."), "G82:\n{}", out.program);
    assert!(out.program.contains("G99 G73 X40. Y10. Z-15. R2. Q3. F180."), "G73:\n{}", out.program);
    assert!(out.program.contains("G99 G83 X50. Y10. Z-20. R2. Q4. F150."), "G83 no L:\n{}", out.program);
    assert!(out.program.contains("G99 G83 X60. Y10. Z-20. R2. Q4. L0.5 F150."), "G83 with L:\n{}", out.program);
    assert!(out.program.contains("G99 G85 X70. Y10. Z-12. R2. F120."), "G85:\n{}", out.program);
    assert!(out.program.contains("G99 G89 X80. Y10. Z-12. R2. P0.25 F120."), "G89:\n{}", out.program);

    // G98 option + G84 with Q on EVERY hole line (first_move: 1 so the preceding Rapid sets initial Z)
    let tap_recs = vec![
        p("OperationName", json!("TapRH")),
        p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 4, name: "M6 TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Tap, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(500.0),
        }),
        Record::Cycle(CycleRec {
            kind: CycleKind::Tap, x: 25.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(500.0),
        }),
        Record::Section { begin: false },
    ];
    let tap = run_mill(&tap_recs, &vmc_mch(), &json!({ "cycleRetract": "G98" }));
    assert!(tap.warnings.is_empty(), "{:?}", tap.warnings);
    assert!(tap.program.contains("G98 G84 X10. Y10. Z-10. R2. Q1. F500."), "G98 G84 Q1:\n{}", tap.program);
    assert!(tap.program.contains("\nX25. Y10. Q1.\n"), "G84 second hole Q1:\n{}", tap.program);

    // G74 left-hand tap with M04 and Q on every hole
    let ltap_recs = vec![
        p("OperationName", json!("TapLH")),
        p("TapHand", json!("left")),
        p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 5, name: "M6 LH TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        cyc(CycleKind::Tap, (10.0, 10.0), 2.0, -10.0, 0.0, 0.0, 500.0),
        Record::Section { begin: false },
    ];
    let ltap = run_mill(&ltap_recs, &vmc_mch(), &Value::Null);
    assert!(ltap.warnings.is_empty(), "{:?}", ltap.warnings);
    assert!(ltap.program.contains("S500 M04"), "G74 uses M04:\n{}", ltap.program);
    assert!(ltap.program.contains("G99 G74 X10. Y10. Z-10. R2. Q1. F500."), "G74:\n{}", ltap.program);

    // G76 fine bore when spindle.orientation: true
    let mut orient_mch = vmc_mch();
    orient_mch["spindle"] = json!({ "orientation": true });
    let fb_recs = vec![
        p("OperationName", json!("FineBore")),
        p("SpindleSpeed", json!(1200.0)),
        Record::Tool { number: 6, name: "BORING BAR".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::FineBore, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -15.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.2, first_move: 1, feed: Some(100.0),
        }),
        mv(MoveKind::Feed, 10.0, 10.0, -15.0, Some(100.0)),
        mv(MoveKind::Rapid, 10.0, 10.5, -15.0, None),
        mv(MoveKind::Rapid, 10.0, 10.5, 2.0, None),
        Record::Section { begin: false },
    ];
    let fb = run_mill(&fb_recs, &orient_mch, &Value::Null);
    assert!(fb.warnings.is_empty(), "{:?}", fb.warnings);
    assert!(fb.program.contains("G99 G76 X10. Y10. Z-15. R2. P0.2 Q0.5 F100."), "G76:\n{}", fb.program);
}

#[test]
fn mill_program_number_valid_o_word() {
    let recs = vec![
        p("OperationName", json!("Num")),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        mv(MoveKind::Feed, 10.0, 0.0, 10.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let id = ProgramId { number: 1234, numbered: true, comment: "TEST".into(), notes: Vec::new() };
    let out = engine::run_program_with(&mill_cps(), &vmc_mch(), &cnc::serialize(&recs), &Value::Null, &id)
        .expect("run_program_with");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.starts_with("O1234\n"), "O1234:\n{}", out.program);
}

#[test]
fn mill_use_radius_arcs_negative_r_over_180_deg() {
    let recs = vec![
        p("OperationName", json!("RadiusArcs")),
        p("SpindleSpeed", json!(5000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        // 90-deg CCW from (10,0) to (0,10) about (0,0) -> +R10.
        arc(0.0, 10.0, 5.0, 400.0, (0.0, 0.0), true, ArcPlane::Xy),
        // 270-deg CCW from (0,10) to (10,0) about (0,0) -> -R10.
        arc(10.0, 0.0, 5.0, 400.0, (0.0, 0.0), true, ArcPlane::Xy),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &vmc_mch(), &json!({ "useRadiusArcs": true }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G03 X0. Y10. Z5. R10. F400."), "90-deg +R:\n{}", out.program);
    assert!(out.program.contains("G03 X10. Y0. Z5. R-10."), "270-deg -R:\n{}", out.program);
}

#[test]
fn mill_g98_cycle_keeps_initial_z_for_rapid_z_order() {
    let recs = vec![
        p("OperationName", json!("G98RapidOrder")),
        p("SpindleSpeed", json!(2000.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 25.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(200.0),
        }),
        // After G98 cycle, tool is at initial Z=25., so rapid to (40,50,5) is DOWN in Z -> XY must move FIRST.
        mv(MoveKind::Rapid, 40.0, 50.0, 5.0, None),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &vmc_mch(), &json!({ "cycleRetract": "G98" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let after_g80: Vec<&str> = out.program.lines().skip_while(|l| *l != "G80").collect();
    let i_xy = after_g80.iter().position(|l| *l == "G00 X40. Y50.").expect("G00 X40. Y50. after G80");
    let i_z = after_g80.iter().position(|l| *l == "G00 Z5.").expect("G00 Z5. after G80");
    assert!(i_xy < i_z, "after G98 cycle at Z25., rapid down to Z5. must move XY first:\n{after_g80:?}");
}
