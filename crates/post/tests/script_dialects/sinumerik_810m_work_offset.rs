//! #9793: a change of `WorkOffset`, `OriginX`/`OriginY`/`OriginZ`, or
//! `SetupChange` resets tracked modal XY/Z state (`xyUnknown`, `curX`,
//! `curY`, `curZ`) and retracts Z safely in `sinumerik-810m.cps`, even on
//! a tool-less CL stream without `"home"`, while repeating the same
//! offset and origin keeps modal position.
//!
//! Gate map (#9793): covers assets/posts/sinumerik-810m.cps,
//! camcraft_post::post::engine.

use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("missing {rel}: {e}"))
}

fn cps() -> String {
    read("assets/posts/sinumerik-810m.cps")
}

fn emco_vmc200_mirror() -> Value {
    let parsed = parse_mch(&read("assets/machines/emco-vmc-200.mch")).expect("EMCO VMC-200 parses");
    machine::mirror(&parsed)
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

#[test]
fn toolless_work_offset_switch_into_cycle_retracts_and_resets_xy_z() {
    for retract_plane in [5.0, 12.0] {
        let recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("SpindleSpeed", json!(2000.0)),
            p("ClearancePlane", json!(12.0)),
            p("RetractPlane", json!(retract_plane)),
            Record::Tool { number: 2, name: "DRILL".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 20.0, retract_plane, None),
            mv(MoveKind::Feed, 10.0, 20.0, -2.0, Some(300.0)),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(2)),
            p("SpindleSpeed", json!(2000.0)),
            p("ClearancePlane", json!(12.0)),
            p("RetractPlane", json!(retract_plane)),
            Record::Section { begin: true },
            cyc(CycleKind::Drill, (10.0, 20.0), 1.0, -10.0, 2, 150.0),
            Record::Section { begin: false },
        ];
        let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&recs)).expect("runs");
        assert!(out.warnings.is_empty(), "retract={retract_plane}: {:?}", out.warnings);
        let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
        let i_ret = op2.iter().position(|l| *l == "G0 G53 Z0 D0").unwrap_or_else(|| {
            panic!("retract={retract_plane}: Op2 must emit G0 G53 Z0 D0 first:\n{}", out.program)
        });
        let i_z = op2.iter().position(|l| *l == "G0 Z12").unwrap_or_else(|| {
            panic!("retract={retract_plane}: Op2 must emit G0 Z12 clearance traverse:\n{}", out.program)
        });
        let i_xy = op2.iter().position(|l| *l == "G0 X10 Y20").unwrap_or_else(|| {
            panic!("retract={retract_plane}: Op2 must emit G0 X10 Y20 before L81:\n{}", out.program)
        });
        let i_call = op2.iter().position(|l| *l == "L81 P1").expect("L81 P1");
        assert!(
            i_ret < i_xy && i_xy < i_z && i_z < i_call,
            "retract={retract_plane}: expected G53 Z0 -> X10 Y20 -> Z12 -> L81:\n{op2:?}"
        );
    }
}

#[test]
fn toolless_origin_shifts_x_y_z_into_cycle_retract_and_reset_xy_z() {
    for (label, ox, oy, oz, want_z, want_xy) in [
        ("OriginX", 25.0, 0.0, 0.0, "G0 Z12", "G0 X-15 Y20"),
        ("OriginY", 0.0, 10.0, 0.0, "G0 Z12", "G0 X10 Y10"),
        ("OriginZ", 0.0, 0.0, 5.0, "G0 Z7", "G0 X10 Y20"),
    ] {
        let recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("OriginX", json!(0.0)),
            p("OriginY", json!(0.0)),
            p("OriginZ", json!(0.0)),
            p("SpindleSpeed", json!(2000.0)),
            p("ClearancePlane", json!(12.0)),
            p("RetractPlane", json!(5.0)),
            Record::Tool { number: 2, name: "DRILL".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 20.0, 5.0, None),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(1)),
            p("OriginX", json!(ox)),
            p("OriginY", json!(oy)),
            p("OriginZ", json!(oz)),
            p("SpindleSpeed", json!(2000.0)),
            p("ClearancePlane", json!(12.0)),
            p("RetractPlane", json!(5.0)),
            Record::Section { begin: true },
            cyc(CycleKind::Drill, (10.0, 20.0), 1.0, -10.0, 1, 150.0),
            Record::Section { begin: false },
        ];
        let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&recs)).expect("runs");
        assert!(out.warnings.is_empty(), "{label}: {:?}", out.warnings);
        let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
        let i_ret = op2.iter().position(|l| *l == "G0 G53 Z0 D0").expect("safe retract");
        let i_z = op2.iter().position(|l| *l == want_z).unwrap_or_else(|| panic!("{label}: missing {want_z}:\n{op2:?}"));
        let i_xy = op2.iter().position(|l| *l == want_xy).unwrap_or_else(|| panic!("{label}: missing {want_xy}:\n{op2:?}"));
        let i_call = op2.iter().position(|l| *l == "L81 P1").expect("L81 P1");
        assert!(i_ret < i_xy && i_xy < i_z && i_z < i_call, "{label}: G53 Z0 -> XY -> Z -> L81:\n{op2:?}");
    }
}

#[test]
fn toolless_work_offset_feed_and_arc_first_and_setup_change_retract_and_reset() {
    for is_arc in [false, true] {
        let recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("SpindleSpeed", json!(2000.0)),
            p("ClearancePlane", json!(12.0)),
            p("RetractPlane", json!(5.0)),
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 20.0, 5.0, None),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(2)),
            p("SpindleSpeed", json!(2000.0)),
            p("ClearancePlane", json!(12.0)),
            p("RetractPlane", json!(5.0)),
            p("StartX", json!(10.0)),
            p("StartY", json!(20.0)),
            p("StartZ", json!(5.0)),
            Record::Section { begin: true },
            if is_arc {
                arc(20.0, 20.0, 5.0, 300.0, (15.0, 20.0), false)
            } else {
                mv(MoveKind::Feed, 20.0, 20.0, 5.0, Some(300.0))
            },
            Record::Section { begin: false },
        ];
        let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&recs)).expect("runs");
        assert!(out.warnings.is_empty(), "is_arc={is_arc}: {:?}", out.warnings);
        let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
        let i_ret = op2.iter().position(|l| *l == "G0 G53 Z0 D0").expect("safe retract");
        let i_z12 = op2.iter().position(|l| *l == "G0 Z12").expect("G0 Z12");
        let i_xy = op2.iter().position(|l| *l == "G0 X10 Y20").expect("G0 X10 Y20");
        let i_cut = op2.iter().position(|l| l.starts_with(if is_arc { "G2 " } else { "G1 " })).expect("cut");
        assert!(i_ret < i_xy && i_xy < i_z12 && i_z12 < i_cut, "is_arc={is_arc}:\n{op2:?}");
    }

    let setup_recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(12.0)),
        p("SetupChange", json!("Setup2")),
        p("AfterOperation", json!("stop")),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 20.0, 12.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(12.0)),
        Record::Section { begin: true },
        cyc(CycleKind::Drill, (10.0, 20.0), 1.0, -10.0, 1, 150.0),
        Record::Section { begin: false },
    ];
    let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&setup_recs)).expect("runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
    assert!(op2.contains(&"G0 Z12") && op2.contains(&"G0 X10 Y20"), "SetupChange in G54 must re-emit Z12 and XY:\n{op2:?}");
}

#[test]
fn repeating_same_work_offset_and_origin_keeps_modal_position() {
    let recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Tool { number: 2, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 20.0, 5.0, None),
        Record::Section { begin: false },
        p("OperationName", json!("Op2")),
        p("WorkOffset", json!(1)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(12.0)),
        p("RetractPlane", json!(5.0)),
        Record::Section { begin: true },
        cyc(CycleKind::Drill, (10.0, 20.0), 1.0, -10.0, 1, 150.0),
        Record::Section { begin: false },
    ];
    let out = engine::run(&cps(), &emco_vmc200_mirror(), &cnc::serialize(&recs)).expect("runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let op2: Vec<&str> = out.program.lines().skip_while(|l| !l.contains("OPERATION: Op2")).collect();
    let before_cycle: Vec<&str> = op2.iter().copied().take_while(|l| *l != "L81 P1").collect();
    assert!(
        !before_cycle.iter().any(|l| l.starts_with("G0 ")),
        "repeating same offset and origin at (10, 20, 5) must emit no redundant G0 before L81:\n{}",
        out.program
    );
}
