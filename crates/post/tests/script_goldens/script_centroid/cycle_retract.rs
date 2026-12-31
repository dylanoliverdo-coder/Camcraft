//! Centroid CNC12 / Acorn mill: G98 canned-cycle Z tracking (#9725).
//!
//! When a `G98` canned cycle starts with unknown Z (for example right after
//! `M06` or a safe Z retract), the control returns to that unknown initial
//! height after each hole, not to the R plane. The next rapid must therefore
//! state its Z word even when its target Z equals R.
//!
//! Provenance: clean-room tests against Centroid CNC12 Mill Operator's Manual
//! G98/G99 cycle retract behavior cited in #9725.
//!
//! Gate map (#9725): covers assets/posts/centroid-mill.cps,
//! camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

fn mill_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps"))
        .expect("read centroid-mill.cps")
}

fn vmc_mch() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch"))
            .expect("read 3axis-vmc.mch"),
    )
    .expect("parse 3axis-vmc.mch")
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn cyc_at(
    kind: CycleKind,
    xy: (f64, f64),
    r_z: f64,
    bottom_z: f64,
    peck: f64,
    feed: f64,
    first_move: usize,
) -> Record {
    Record::Cycle(CycleRec {
        kind,
        x: xy.0,
        y: xy.1,
        r_z,
        bottom_z,
        entry_z: 0.0,
        peck,
        dwell: 0.0,
        first_move,
        feed: Some(feed),
    })
}

fn run_mill(recs: &[Record], opts: &Value) -> String {
    let out = engine::run_with(&mill_cps(), &vmc_mch(), &cnc::serialize(recs), opts)
        .expect("centroid-mill runs");
    assert!(out.warnings.is_empty(), "unexpected warnings: {:?}", out.warnings);
    out.program
}

/// Two-operation Drill job from #9725: one tool, Op 1 plain drill cycle at R=21
/// (optionally preceded by a rapid to clearance above R), Op 2 same-tool rapid
/// to (0, 0, 21) followed by feed to Z18.
fn two_drill_ops(op1_clearance_z: Option<f64>) -> Vec<Record> {
    let mut recs = vec![
        p("OperationName", json!("Drill1")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL 6MM".into() },
        Record::Section { begin: true },
    ];
    if let Some(cz) = op1_clearance_z {
        recs.push(mv(MoveKind::Rapid, -18.0, 0.0, cz, None));
    }
    let first_move = usize::from(op1_clearance_z.is_some());
    recs.extend([
        cyc_at(CycleKind::Drill, (-18.0, 0.0), 21.0, 16.0, 0.0, 620.0, first_move),
        mv(MoveKind::Feed, -18.0, 0.0, 16.0, Some(620.0)),
        mv(MoveKind::Rapid, -18.0, 0.0, 21.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Drill2")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 21.0, None),
        mv(MoveKind::Feed, 0.0, 0.0, 18.0, Some(620.0)),
        mv(MoveKind::Rapid, 0.0, 0.0, 26.0, None),
        Record::Section { begin: false },
    ]);
    recs
}

#[test]
fn g98_two_drill_ops_without_prior_z_emits_z_on_next_rapid() {
    let pr = run_mill(&two_drill_ops(None), &json!({ "cycleRetract": "G98" }));
    assert!(
        pr.contains("G98 G81 X-18. Y0. Z16. R21. F620."),
        "Op 1 G98 G81 expected:\n{pr}"
    );
    let after_g80: Vec<&str> = pr.lines().skip_while(|l| *l != "G80").collect();
    let i_xy = after_g80
        .iter()
        .position(|l| *l == "G00 X0. Y0.")
        .expect("G00 X0. Y0. after G80");
    let i_z = after_g80
        .iter()
        .position(|l| *l == "G00 Z21.")
        .expect("G00 Z21. must be emitted after G98 cycle with unknown initial Z");
    let i_feed = after_g80
        .iter()
        .position(|l| *l == "G01 X0. Y0. Z18. F620.")
        .expect("G01 feed after rapid");
    assert!(i_xy < i_z && i_z < i_feed, "expected XY then Z21. then G01:\n{after_g80:?}");
}

#[test]
fn g99_control_two_drill_ops_omits_redundant_z_at_r() {
    let g99 = run_mill(&two_drill_ops(None), &json!({ "cycleRetract": "G99" }));
    let def = run_mill(&two_drill_ops(None), &Value::Null);
    assert_eq!(g99, def, "default cycleRetract equals explicit G99");
    assert!(
        g99.contains("G99 G81 X-18. Y0. Z16. R21. F620."),
        "Op 1 G99 G81 expected:\n{g99}"
    );
    let after_g80: Vec<&str> = g99.lines().skip_while(|l| *l != "G80").collect();
    let i_xy = after_g80
        .iter()
        .position(|l| *l == "G00 X0. Y0.")
        .expect("G00 X0. Y0. after G80");
    let i_feed = after_g80
        .iter()
        .position(|l| *l == "G01 X0. Y0. Z18. F620.")
        .expect("G01 feed after rapid");
    assert_eq!(
        &after_g80[i_xy + 1..i_feed],
        &[] as &[&str],
        "with G99 tool stands at R21., so no redundant G00 Z21. before G01:\n{after_g80:?}"
    );
}

#[test]
fn g98_control_with_clearance_over_r_before_cycle_keeps_rapid_order() {
    let pr = run_mill(&two_drill_ops(Some(26.0)), &json!({ "cycleRetract": "G98" }));
    let after_g80: Vec<&str> = pr.lines().skip_while(|l| *l != "G80").collect();
    let i_xy = after_g80
        .iter()
        .position(|l| *l == "G00 X0. Y0.")
        .expect("G00 X0. Y0. after G80");
    let i_z = after_g80
        .iter()
        .position(|l| *l == "G00 Z21.")
        .expect("G00 Z21. after G80");
    let i_feed = after_g80
        .iter()
        .position(|l| *l == "G01 X0. Y0. Z18. F620.")
        .expect("G01 feed after rapid");
    assert!(i_xy < i_z && i_z < i_feed, "expected XY then Z21. then G01:\n{after_g80:?}");
}

#[test]
fn g98_same_xy_rapid_after_unknown_initial_z_emits_z() {
    let recs = vec![
        p("OperationName", json!("Drill1")),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL".into() },
        Record::Section { begin: true },
        cyc_at(CycleKind::Drill, (10.0, 10.0), 21.0, 16.0, 0.0, 620.0, 0),
        mv(MoveKind::Feed, 10.0, 10.0, 16.0, Some(620.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 21.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Drill2")),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 21.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 10.0, Some(620.0)),
        Record::Section { begin: false },
    ];
    let pr = run_mill(&recs, &json!({ "cycleRetract": "G98" }));
    let after_g80: Vec<&str> = pr.lines().skip_while(|l| *l != "G80").collect();
    let i_z = after_g80
        .iter()
        .position(|l| *l == "G00 Z21.")
        .expect("G00 Z21. must be emitted at same XY after G98 with unknown Z");
    let i_feed = after_g80
        .iter()
        .position(|l| *l == "G01 X10. Y10. Z10. F620.")
        .expect("G01 feed");
    assert!(i_z < i_feed, "G00 Z21. must precede G01:\n{after_g80:?}");
}

#[test]
fn g98_cycle_signature_change_without_rapid_preserves_unknown_z() {
    let recs = vec![
        p("OperationName", json!("MultiCycle")),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "DRILL".into() },
        Record::Section { begin: true },
        cyc_at(CycleKind::Drill, (-18.0, 0.0), 21.0, 16.0, 0.0, 500.0, 0),
        mv(MoveKind::Feed, -18.0, 0.0, 16.0, Some(500.0)),
        mv(MoveKind::Rapid, -18.0, 0.0, 21.0, None),
        cyc_at(CycleKind::Deep, (0.0, 0.0), 21.0, 5.0, 3.0, 400.0, 2),
        mv(MoveKind::Feed, 0.0, 0.0, 5.0, Some(400.0)),
        mv(MoveKind::Rapid, 0.0, 0.0, 21.0, None),
        mv(MoveKind::Rapid, 10.0, 0.0, 21.0, None),
        mv(MoveKind::Feed, 10.0, 0.0, 15.0, Some(400.0)),
        Record::Section { begin: false },
    ];
    let pr = run_mill(&recs, &json!({ "cycleRetract": "G98" }));
    assert!(pr.contains("G98 G81 X-18. Y0. Z16. R21. F500."), "G81:\n{pr}");
    assert!(pr.contains("G98 G83 X0. Y0. Z5. R21. Q3. F400."), "G83:\n{pr}");
    let g83_tail: Vec<&str> = pr.lines().skip_while(|l| !l.starts_with("G98 G83")).collect();
    let i_g80 = g83_tail.iter().position(|l| *l == "G80").expect("G80 after G83");
    let after_g80 = &g83_tail[i_g80..];
    let i_xy = after_g80.iter().position(|l| *l == "G00 X10. Y0.").expect("G00 X10. Y0.");
    let i_z = after_g80.iter().position(|l| *l == "G00 Z21.").expect("G00 Z21. after second cycle");
    let i_feed = after_g80.iter().position(|l| *l == "G01 X10. Y0. Z15. F400.").expect("G01 feed");
    assert!(i_xy < i_z && i_z < i_feed, "expected XY then Z21. then G01:\n{after_g80:?}");
}

#[test]
fn g98_after_safe_retract_home_preserves_unknown_z() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("SpindleSpeed", json!(4000.0)),
        p("AfterOperation", json!("home")),
        Record::Tool { number: 1, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, -30.0, 0.0, 26.0, None),
        mv(MoveKind::Feed, -30.0, 0.0, 20.0, Some(500.0)),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL".into() },
        Record::Section { begin: true },
        cyc_at(CycleKind::Drill, (0.0, 0.0), 21.0, 16.0, 0.0, 620.0, 2),
        mv(MoveKind::Feed, 0.0, 0.0, 16.0, Some(620.0)),
        mv(MoveKind::Rapid, 0.0, 0.0, 21.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op3")),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, 21.0, None),
        mv(MoveKind::Feed, 20.0, 0.0, 16.0, Some(620.0)),
        Record::Section { begin: false },
    ];
    let pr = run_mill(&recs, &json!({ "cycleRetract": "G98" }));
    let after_g80: Vec<&str> = pr.lines().skip_while(|l| *l != "G80").collect();
    let i_xy = after_g80.iter().position(|l| *l == "G00 X20. Y0.").expect("G00 X20. Y0.");
    let i_z = after_g80.iter().position(|l| *l == "G00 Z21.").expect("G00 Z21. after home + G98");
    let i_feed = after_g80.iter().position(|l| *l == "G01 X20. Y0. Z16. F620.").expect("G01 feed");
    assert!(i_xy < i_z && i_z < i_feed, "expected XY then Z21. then G01:\n{after_g80:?}");
}
