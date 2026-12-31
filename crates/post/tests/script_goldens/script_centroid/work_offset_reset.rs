//! #9793: a change of `WorkOffset`, `OriginX`/`OriginY`/`OriginZ`, or
//! `SetupChange` resets tracked modal XY/Z state and `cycleInitZ` in
//! `centroid-mill.cps`, retracts Z safely before moving across in XY,
//! positions to the start of feed/arc/cycle-first sections (or refuses by
//! name when unknown), and keeps modal state when the same offset repeats.
//!
//! Gate map (#9793): covers assets/posts/centroid-mill.cps,
//! camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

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

fn arc(x: f64, y: f64, z: f64, feed: f64, center: (f64, f64), ccw: bool) -> Record {
    Record::Move(MoveRec { kind: MoveKind::Feed, x, y, z, feed: Some(feed), center: Some(center), ccw, plane: ArcPlane::Xy, abc: None })
}

fn cyc(kind: CycleKind, xy: (f64, f64), r_z: f64, bottom_z: f64, first_move: usize, feed: f64) -> Record {
    Record::Cycle(CycleRec { kind, x: xy.0, y: xy.1, r_z, bottom_z, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move, feed: Some(feed) })
}

fn run_mill(recs: &[Record], opts: &Value) -> engine::PostOutput {
    engine::run_with(&mill_cps(), &vmc_mch(), &cnc::serialize(recs), opts).expect("centroid-mill runs")
}

fn op2_lines(program: &str) -> Vec<&str> {
    program.lines().skip_while(|l| *l != "; Op2").collect()
}

fn assert_retract_xy_z_feed(lines: &[&str], retract_word: &str, xy: &str, z: &str, label: &str) {
    let i_ret = lines.iter().position(|l| l.contains(retract_word)).unwrap_or_else(|| {
        panic!("{label}: missing safe retract {retract_word}:\n{lines:?}")
    });
    let i_xy = lines.iter().position(|l| *l == xy).unwrap_or_else(|| {
        panic!("{label}: missing {xy}:\n{lines:?}")
    });
    let i_z = lines.iter().position(|l| *l == z).unwrap_or_else(|| {
        panic!("{label}: missing {z}:\n{lines:?}")
    });
    let i_feed = lines.iter().position(|l| l.starts_with("G01 ") || l.starts_with("G02 ") || l.starts_with("G03 "))
        .unwrap_or_else(|| panic!("{label}: missing cut line:\n{lines:?}"));
    assert!(i_ret < i_xy && i_xy < i_z && i_z < i_feed, "{label}: expected retract -> XY -> Z -> cut:\n{lines:?}");
}

#[test]
fn work_offset_switch_with_same_tool_retracts_then_writes_xy_then_z() {
    for after in [None, Some("stop"), Some("home")] {
        let mut recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("SpindleSpeed", json!(3000.0)),
        ];
        if let Some(a) = after {
            recs.push(p("AfterOperation", json!(a)));
        }
        recs.extend([
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(2)),
            p("SpindleSpeed", json!(3000.0)),
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 40.0, 10.0, 60.0, None),
            mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0)),
            Record::Section { begin: false },
        ]);
        let out = run_mill(&recs, &Value::Null);
        assert!(out.warnings.is_empty(), "after={after:?}: {:?}", out.warnings);
        let op2 = op2_lines(&out.program);
        assert!(op2.contains(&"G90 G55"), "after={after:?} expected G55:\n{}", out.program);
        if after == Some("home") {
            let i_home = out.program.lines().position(|l| l == "G91 G28 Z0.").expect("Op1 home retract");
            let i_g55 = out.program.lines().position(|l| l == "G90 G55").expect("G90 G55");
            assert!(i_home < i_g55, "Op1 home retract precedes G55:\n{}", out.program);
            let i_xy = op2.iter().position(|l| *l == "G00 X40. Y10.").expect("XY");
            let i_z = op2.iter().position(|l| *l == "G00 Z60.").expect("Z60");
            let i_feed = op2.iter().position(|l| l.starts_with("G01 ")).expect("G01");
            assert!(i_xy < i_z && i_z < i_feed, "after=home XY -> Z60 -> G01:\n{op2:?}");
        } else {
            assert_retract_xy_z_feed(&op2, "G28", "G00 X40. Y10.", "G00 Z60.", &format!("after={after:?}"));
        }
    }
}

#[test]
fn origin_shifts_x_y_z_with_same_offset_retract_and_reset_modal_position() {
    for (label, ox, oy, oz, want_xy, want_z) in [
        ("OriginX", 50.0, 0.0, 0.0, "G00 X-40. Y10.", "G00 Z60."),
        ("OriginY", 0.0, 25.0, 0.0, "G00 X10. Y-15.", "G00 Z60."),
        ("OriginZ", 0.0, 0.0, 10.0, "G00 X10. Y10.", "G00 Z50."),
    ] {
        let recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("OriginX", json!(0.0)),
            p("OriginY", json!(0.0)),
            p("OriginZ", json!(0.0)),
            p("SpindleSpeed", json!(3000.0)),
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(1)),
            p("OriginX", json!(ox)),
            p("OriginY", json!(oy)),
            p("OriginZ", json!(oz)),
            p("SpindleSpeed", json!(3000.0)),
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 60.0, None),
            mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
            Record::Section { begin: false },
        ];
        let out = run_mill(&recs, &Value::Null);
        assert!(out.warnings.is_empty(), "{label}: {:?}", out.warnings);
        let op2 = op2_lines(&out.program);
        assert_retract_xy_z_feed(&op2, "G28", want_xy, want_z, label);
    }
}

#[test]
fn work_offset_switch_with_g98_cycle_first_establishes_start_height_or_refuses() {
    let base = |with_clearance: bool| {
        let mut recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("SpindleSpeed", json!(3000.0)),
            Record::Tool { number: 2, name: "DRILL".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
            mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(2)),
            p("SpindleSpeed", json!(3000.0)),
        ];
        if with_clearance {
            recs.push(p("ClearancePlane", json!(10.0)));
        }
        recs.extend([
            Record::Tool { number: 2, name: "DRILL".into() },
            Record::Section { begin: true },
            cyc(CycleKind::Drill, (10.0, 10.0), 2.0, -10.0, 3, 200.0),
            mv(MoveKind::Rapid, 40.0, 50.0, 26.0, None),
            Record::Section { begin: false },
        ]);
        recs
    };

    let out = run_mill(&base(true), &json!({ "cycleRetract": "G98" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2 = op2_lines(&out.program);
    let i_ret = op2.iter().position(|l| l.contains("G28")).expect("safe retract in Op2");
    let i_xy0 = op2.iter().position(|l| *l == "G00 X10. Y10.").expect("G00 X10. Y10. before cycle");
    let i_z10 = op2.iter().position(|l| *l == "G00 Z10.").expect("G00 Z10. real start height");
    let i_cyc = op2.iter().position(|l| l.starts_with("G98 G81 ")).expect("G98 G81");
    assert!(i_ret < i_xy0 && i_xy0 < i_z10 && i_z10 < i_cyc, "expected retract -> XY -> Z10 -> G98 G81:\n{op2:?}");
    let after_g80: Vec<&str> = op2.iter().copied().skip_while(|l| *l != "G80").collect();
    assert!(
        after_g80.contains(&"G00 Z26.") && after_g80.contains(&"G00 X40. Y50."),
        "G55 G98 cycle must use Z10 (not G54 Z=26), so rapid to Z26 emits G00 Z26.:\n{after_g80:?}"
    );

    let refused = run_mill(&base(false), &json!({ "cycleRetract": "G98" }));
    assert!(
        refused.warnings.iter().any(|w| w.contains("G98") && w.contains("unknown")),
        "G98 without ClearancePlane/RetractPlane/StartZ must refuse by name: {:?}",
        refused.warnings
    );
    assert!(!refused.program.contains("G81"), "refused G98 cycle must not emit G81:\n{}", refused.program);
}

#[test]
fn repeating_same_work_offset_and_origin_emits_no_redundant_rapid() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2 = op2_lines(&out.program);
    let before_feed: Vec<&str> = op2.iter().copied().take_while(|l| !l.starts_with("G01 ")).collect();
    assert!(
        !before_feed.iter().any(|l| l.starts_with("G00 ")),
        "repeating same offset and origin at same point must emit no new G00 line:\n{}",
        out.program
    );
}

#[test]
fn feed_and_arc_first_after_offset_or_m06_position_to_start_or_refuse() {
    for (case, tool2, wcs2) in [("G55", 1, 2), ("M06", 2, 1)] {
        for is_arc in [false, true] {
            for with_start in [false, true] {
                let mut recs = vec![
                    p("OperationName", json!("Op1")),
                    p("WorkOffset", json!(1)),
                    p("SpindleSpeed", json!(3000.0)),
                    Record::Tool { number: 1, name: "T1".into() },
                    Record::Section { begin: true },
                    mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
                    mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
                    mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
                    Record::Section { begin: false },
                    p("OperationName", json!("Op2")),
                    p("WorkOffset", json!(wcs2)),
                    p("SpindleSpeed", json!(3000.0)),
                ];
                if with_start {
                    recs.extend([p("StartX", json!(10.0)), p("StartY", json!(10.0)), p("StartZ", json!(5.0))]);
                }
                recs.extend([
                    Record::Tool { number: tool2, name: format!("T{tool2}") },
                    Record::Section { begin: true },
                    if is_arc {
                        arc(20.0, 10.0, 5.0, 300.0, (15.0, 10.0), false)
                    } else {
                        mv(MoveKind::Feed, 20.0, 10.0, 5.0, Some(300.0))
                    },
                    Record::Section { begin: false },
                ]);
                let out = run_mill(&recs, &Value::Null);
                let tag = format!("{case} arc={is_arc} start={with_start}");
                if with_start {
                    assert!(out.warnings.is_empty(), "{tag}: {:?}", out.warnings);
                    let op2 = op2_lines(&out.program);
                    assert_retract_xy_z_feed(
                        &op2,
                        if tool2 == 2 { "M06" } else { "G28" },
                        "G00 X10. Y10.",
                        "G00 Z5.",
                        &tag,
                    );
                } else {
                    assert!(
                        out.warnings.iter().any(|w| w.contains("unknown in current offset")),
                        "{tag}: expected unknown start refusal, got {:?}\n{}",
                        out.warnings,
                        out.program
                    );
                    let op2 = op2_lines(&out.program);
                    assert!(!op2.iter().any(|l| l.starts_with("G01 ") || l.starts_with("G02 ")), "{tag}: cut emitted despite unknown start:\n{op2:?}");
                }
            }
        }
    }
}

#[test]
fn setup_change_in_same_offset_retracts_and_resets_modal_position() {
    for (ask, stop_word) in [(Some("stop"), "M00"), (Some("optional-stop"), "M01"), (None, "M00")] {
        for (first_z, want_z) in [(26.0, "G00 Z26."), (5.0, "G00 Z5."), (60.0, "G00 Z60.")] {
            let mut recs = vec![
                p("OperationName", json!("Op1")),
                p("WorkOffset", json!(1)),
                p("SpindleSpeed", json!(3000.0)),
                p("SetupChange", json!("Setup2")),
            ];
            if let Some(a) = ask {
                recs.push(p("AfterOperation", json!(a)));
            }
            recs.extend([
                Record::Tool { number: 1, name: "T1".into() },
                Record::Section { begin: true },
                mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
                mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
                mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
                Record::Section { begin: false },
                p("OperationName", json!("Op2")),
                p("WorkOffset", json!(1)),
                p("SpindleSpeed", json!(3000.0)),
                Record::Tool { number: 1, name: "T1".into() },
                Record::Section { begin: true },
                mv(MoveKind::Rapid, 10.0, 10.0, first_z, None),
                mv(MoveKind::Feed, 10.0, 10.0, 2.0, Some(300.0)),
                Record::Section { begin: false },
            ]);
            let out = run_mill(&recs, &Value::Null);
            assert!(out.warnings.is_empty(), "ask={ask:?} z={first_z}: {:?}", out.warnings);
            let lines: Vec<&str> = out.program.lines().collect();
            let i_ret = lines.iter().position(|l| *l == "G91 G28 Z0.").expect("retract before setup stop");
            let i_note = lines.iter().position(|l| *l == "; SETUP CHANGE - NEXT: Setup2").expect("SETUP CHANGE note");
            let i_stop = lines.iter().position(|l| *l == stop_word).expect("setup stop word");
            let i_op2 = lines.iter().position(|l| *l == "; Op2").expect("; Op2");
            assert!(i_ret < i_note && i_note < i_stop && i_stop < i_op2, "retract -> note -> {stop_word} -> Op2:\n{lines:?}");
            let op2 = &lines[i_op2..];
            let i_xy = op2.iter().position(|l| *l == "G00 X10. Y10.").expect("Op2 G00 X10. Y10.");
            let i_z = op2.iter().position(|l| *l == want_z).expect("Op2 G00 Z");
            let i_feed = op2.iter().position(|l| l.starts_with("G01 ")).expect("Op2 G01");
            assert!(i_xy < i_z && i_z < i_feed, "Op2 XY -> Z -> feed:\n{op2:?}");
        }
    }
}

#[test]
fn g98_with_known_initial_height_rapids_z_up_before_xy() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, -18.0, 0.0, 26.0, None),
        cyc(CycleKind::Drill, (-18.0, 0.0), 21.0, 16.0, 1, 620.0),
        mv(MoveKind::Feed, -18.0, 0.0, 16.0, Some(620.0)),
        mv(MoveKind::Rapid, -18.0, 0.0, 26.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "DRILL 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 30.0, 15.0, 35.0, None),
        mv(MoveKind::Feed, 30.0, 15.0, 18.0, Some(620.0)),
        Record::Section { begin: false },
    ];
    let out = run_mill(&recs, &json!({ "cycleRetract": "G98" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G98 G81 X-18. Y0. Z16. R21. F620."), "Op1 G98 G81:\n{}", out.program);
    let after_g80: Vec<&str> = out.program.lines().skip_while(|l| *l != "G80").collect();
    let i_z = after_g80.iter().position(|l| *l == "G00 Z35.").expect("G00 Z35. after G80");
    let i_xy = after_g80.iter().position(|l| *l == "G00 X30. Y15.").expect("G00 X30. Y15. after G80");
    let i_feed = after_g80.iter().position(|l| *l == "G01 X30. Y15. Z18. F620.").expect("Op2 G01");
    assert!(i_z < i_xy && i_xy < i_feed, "G98 from known Z26 -> Z35 up before X30 Y15:\n{after_g80:?}");
}
