//! #9793: before the first move after a change (work offset, origin, setup or
//! a stop), `sinumerik-810m.cps` writes or refuses each of D, X, Y and Z.
//! Nothing is taken from the section before: the tool offset that the retract
//! cancelled comes back, X/Y goes across at the retract height, and a feed or
//! an arc with no stated start is refused once, with no move of its section.
//!
//! Provenance: our synthetic CL streams; the D rule is the one of
//! `sinumerik.cps` (#4144).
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

fn vmc200() -> Value {
    machine::mirror(&parse_mch(&read("assets/machines/emco-vmc-200.mch")).expect("EMCO VMC-200 parses"))
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn post(mch: &Value, recs: &[Record]) -> engine::PostOutput {
    engine::run(&read("assets/posts/sinumerik-810m.cps"), mch, &cnc::serialize(recs)).expect("runs")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Offset,
    OriginX,
    OriginZ,
    Setup,
    /// A program stop in the same offset and setup: no new frame.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum First {
    RapidHigh,
    RapidLow,
    Feed,
    Arc,
    Cycle,
}

/// Op1 in G54 with T1 ends low, at (10, 10, -2). It states its start: a
/// start that stays from Op1 must not serve Op2.
fn op1(change: Change, tool: bool) -> Vec<Record> {
    let mut recs = vec![
        p("OperationName", json!("Op1")),
        p("WorkOffset", json!(1)),
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(26.0)),
        p("RetractPlane", json!(20.0)),
    ];
    recs.extend(starts(None));
    match change {
        Change::Setup => recs.push(p("SetupChange", json!("Setup2"))),
        Change::Stop => recs.push(p("AfterOperation", json!("stop"))),
        _ => {}
    }
    if tool {
        recs.push(Record::Tool { number: 1, name: "T1".into() });
    }
    recs.extend([
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, -2.0, Some(300.0)),
        Record::Section { begin: false },
    ]);
    recs
}

fn op_params(name: &str, change: Change) -> Vec<Record> {
    let mut recs = vec![p("OperationName", json!(name))];
    match change {
        Change::Offset => recs.push(p("WorkOffset", json!(2))),
        Change::OriginX => recs.push(p("OriginX", json!(5.0))),
        Change::OriginZ => recs.push(p("OriginZ", json!(5.0))),
        _ => {}
    }
    recs.extend([
        p("SpindleSpeed", json!(2000.0)),
        p("ClearancePlane", json!(26.0)),
        p("RetractPlane", json!(20.0)),
    ]);
    recs
}

fn starts(skip: Option<&str>) -> Vec<Record> {
    [("StartX", 40.0), ("StartY", 10.0), ("StartZ", 5.0)]
        .into_iter()
        .filter(|(n, _)| Some(*n) != skip)
        .map(|(n, v)| p(n, json!(v)))
        .collect()
}

fn first_moves(first: First) -> Vec<Record> {
    let arc = |z| {
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 50.0, y: 10.0, z, feed: Some(300.0),
            center: Some((45.0, 10.0)), ccw: false, plane: ArcPlane::Xy, abc: None,
        })
    };
    match first {
        First::RapidHigh => vec![mv(MoveKind::Rapid, 40.0, 10.0, 60.0, None), mv(MoveKind::Feed, 40.0, 10.0, -5.0, Some(300.0))],
        First::RapidLow => vec![mv(MoveKind::Rapid, 40.0, 10.0, 5.0, None), mv(MoveKind::Feed, 40.0, 10.0, -5.0, Some(300.0))],
        First::Feed => vec![mv(MoveKind::Feed, 50.0, 10.0, 5.0, Some(300.0))],
        First::Arc => vec![arc(5.0)],
        First::Cycle => vec![Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 40.0, y: 10.0, r_z: 1.0, bottom_z: -10.0, entry_z: 0.0,
            peck: 0.0, dwell: 0.0, first_move: 2, feed: Some(150.0),
        })],
    }
}

/// The lines of the named operation, up to the next one.
fn op_lines<'a>(program: &'a str, name: &str) -> Vec<&'a str> {
    program
        .lines()
        .skip_while(|l| !l.contains(&format!("OPERATION: {name}")))
        .enumerate()
        .take_while(|(i, l)| *i == 0 || !l.contains("OPERATION: "))
        .map(|(_, l)| l)
        .collect()
}

fn has_word(line: &str, letter: char) -> bool {
    !line.starts_with('(') && line.split_whitespace().any(|w| w.starts_with(letter))
}

/// An axis move in the work offset: not the `G53` retract or home.
fn is_move(line: &str) -> bool {
    !line.starts_with('(')
        && !line.contains("G53")
        && ['X', 'Y', 'Z'].iter().any(|a| has_word(line, *a))
}

#[test]
fn the_tool_offset_is_active_at_each_move_after_a_change() {
    for change in [Change::Offset, Change::OriginX, Change::OriginZ, Change::Setup, Change::Stop] {
        for tool2 in [None, Some(1), Some(2)] {
            for first in [First::RapidHigh, First::RapidLow, First::Feed, First::Arc, First::Cycle] {
                let tag = format!("{change:?} tool={tool2:?} {first:?}");
                let mut recs = op1(change, true);
                recs.extend(op_params("Op2", change));
                recs.extend(starts(None));
                if let Some(n) = tool2 {
                    recs.push(Record::Tool { number: n, name: format!("T{n}") });
                }
                recs.push(Record::Section { begin: true });
                recs.extend(first_moves(first));
                recs.push(Record::Section { begin: false });
                let out = post(&vmc200(), &recs);
                assert!(out.warnings.is_empty(), "{tag}: {:?}", out.warnings);

                let want = format!("D{}", tool2.unwrap_or(1));
                let mut d = String::new();
                for l in out.program.lines().filter(|l| !l.starts_with('(')) {
                    if let Some(w) = l.split_whitespace().find(|w| w.starts_with('D')) {
                        d = w.to_string();
                    }
                    assert!(!is_move(l) || d != "D0", "{tag}: `{l}` moves with D0:\n{}", out.program);
                }
                let op2 = op_lines(&out.program, "Op2");
                assert!(op2.contains(&want.as_str()), "{tag}: {want} comes back:\n{op2:?}");

                // The first move: across at the retract height, then down. After
                // a plain stop the order of #1614 stays: Z<clearance>, then X/Y.
                let moves: Vec<&str> = op2.iter().copied().filter(|l| is_move(l)).collect();
                let z = if change == Change::OriginZ { "Z21" } else { "Z26" };
                let z = if first == First::RapidHigh { if change == Change::OriginZ { "Z55" } else { "Z60" } } else { z };
                let xy = if change == Change::OriginX { "G0 X35 Y10" } else { "G0 X40 Y10" };
                let down = format!("G0 {z}");
                if change == Change::Stop {
                    assert_eq!(moves[0], down, "{tag}: {op2:?}");
                } else {
                    assert_eq!(moves[..2], [xy, down.as_str()], "{tag}: {op2:?}");
                }
                assert!(has_word(moves[0], 'G') && moves[0].starts_with("G0 "), "{tag}: {op2:?}");
            }
        }
    }
}

#[test]
fn a_feed_or_an_arc_with_no_stated_start_is_refused_once_and_writes_no_move() {
    for change in [Change::Offset, Change::OriginX, Change::Setup, Change::Stop] {
        for with_tool in [false, true] {
            for first in [First::Feed, First::Arc] {
                for missing in ["StartX", "StartY", "StartZ"] {
                    let tag = format!("{change:?} tool={with_tool} {first:?} without {missing}");
                    let mut recs = op1(change, true);
                    recs.extend(op_params("Op2", change));
                    recs.extend(starts(Some(missing)));
                    if with_tool {
                        recs.push(Record::Tool { number: 1, name: "T1".into() });
                    }
                    recs.push(Record::Section { begin: true });
                    recs.extend(first_moves(first));
                    // More moves of the refused section: no second refusal.
                    recs.push(mv(MoveKind::Feed, 60.0, 10.0, 5.0, Some(300.0)));
                    recs.push(mv(MoveKind::Rapid, 60.0, 10.0, 26.0, None));
                    recs.push(Record::Section { begin: false });
                    let out = post(&vmc200(), &recs);
                    assert_eq!(out.warnings.len(), 1, "{tag}: {:?}", out.warnings);
                    assert!(
                        out.warnings[0].contains("Op2") && out.warnings[0].contains("no stated StartX, StartY and StartZ"),
                        "{tag}: {:?}",
                        out.warnings
                    );
                    let op2 = op_lines(&out.program, "Op2");
                    assert!(!op2.iter().any(|l| is_move(l)), "{tag}: a refused section writes no move:\n{op2:?}");
                }
            }
        }
    }
}

#[test]
fn the_section_after_a_refused_one_still_goes_across_first() {
    let mut recs = op1(Change::Offset, true);
    recs.extend(op_params("Op2", Change::Offset));
    recs.push(Record::Section { begin: true });
    recs.push(mv(MoveKind::Feed, 50.0, 10.0, -5.0, Some(300.0)));
    recs.push(Record::Section { begin: false });
    // Op3 stays in G55: the offset is not new, but no move was made in it yet.
    recs.extend(op_params("Op3", Change::Offset));
    recs.push(Record::Section { begin: true });
    recs.extend(first_moves(First::RapidLow));
    recs.push(Record::Section { begin: false });
    let out = post(&vmc200(), &recs);
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    let op3 = op_lines(&out.program, "Op3");
    let moves: Vec<&str> = op3.iter().copied().filter(|l| is_move(l)).collect();
    assert_eq!(moves[..2], ["G0 X40 Y10", "G0 Z26"], "{op3:?}");
}

#[test]
fn a_change_with_no_tool_offset_or_no_safe_height_writes_no_move() {
    // No TOOL record at all: the retract cancels an offset that no D word can state again.
    for change in [Change::Offset, Change::Setup, Change::Stop] {
        let mut recs = op1(change, false);
        recs.extend(op_params("Op2", change));
        recs.push(Record::Section { begin: true });
        recs.extend(first_moves(First::RapidLow));
        recs.push(Record::Section { begin: false });
        let out = post(&vmc200(), &recs);
        assert_eq!(out.warnings.len(), 1, "{change:?}: {:?}", out.warnings);
        assert!(out.warnings[0].contains("D number"), "{change:?}: {:?}", out.warnings);
        let op2 = op_lines(&out.program, "Op2");
        assert!(!op2.iter().any(|l| is_move(l)), "{change:?}: {op2:?}");
    }

    // A machine that states no safe Z: the lift is refused by name.
    let mut mch = vmc200();
    mch.as_object_mut().expect("machine").remove("safeRetractZ");
    for with_tool in [false, true] {
        let mut recs = op1(Change::Offset, true);
        recs.extend(op_params("Op2", Change::Offset));
        if with_tool {
            recs.push(Record::Tool { number: 1, name: "T1".into() });
        }
        recs.push(Record::Section { begin: true });
        recs.extend(first_moves(First::RapidLow));
        recs.push(Record::Section { begin: false });
        let out = post(&mch, &recs);
        assert!(out.warnings.iter().any(|w| w.contains("safe Z retract")), "tool={with_tool}: {:?}", out.warnings);
        let op2 = op_lines(&out.program, "Op2");
        assert!(!op2.iter().any(|l| is_move(l)), "tool={with_tool}: {op2:?}");
    }
}

#[test]
fn an_offset_that_changes_after_the_preamble_is_refused_also_at_the_safe_height() {
    // The preamble wrote G54 and Z is up. G55 stated now has no block: the
    // section would be cut in G54.
    for tool in [false, true] {
        for first in [First::RapidHigh, First::RapidLow, First::Feed, First::Arc, First::Cycle] {
            let tag = format!("tool={tool} {first:?}");
            let mut recs = op1(Change::Stop, true);
            recs.extend(op_params("Op2", Change::Stop));
            recs.extend(starts(None));
            if tool {
                recs.push(Record::Tool { number: 2, name: "T2".into() });
            }
            recs.push(Record::Section { begin: true });
            recs.push(p("WorkOffset", json!(2)));
            recs.extend(first_moves(first));
            recs.push(Record::Section { begin: false });
            let out = post(&vmc200(), &recs);
            assert_eq!(out.warnings.len(), 1, "{tag}: {:?}", out.warnings);
            assert!(out.warnings[0].contains("Op2") && out.warnings[0].contains("G55 is not written"), "{tag}: {:?}", out.warnings);
            let op2 = op_lines(&out.program, "Op2");
            assert!(!op2.iter().any(|l| is_move(l)), "{tag}: a refused section writes no move:\n{op2:?}");
        }
    }
}

#[test]
fn an_origin_that_changes_inside_an_open_section_at_the_cut_is_refused() {
    // Z is in the cut and no preamble follows, so no retract comes.
    for axis in ["OriginX", "OriginY", "OriginZ"] {
        for first in [First::RapidHigh, First::RapidLow, First::Feed, First::Arc, First::Cycle] {
            let tag = format!("{axis} {first:?}");
            let mut recs = op1(Change::Offset, true);
            recs.pop(); // the section of Op1 stays open
            recs.push(p("OperationName", json!("Op2")));
            recs.push(p(axis, json!(5.0)));
            recs.extend(first_moves(first));
            recs.push(Record::Section { begin: false });
            let out = post(&vmc200(), &recs);
            assert_eq!(out.warnings.len(), 1, "{tag}: {:?}", out.warnings);
            assert!(out.warnings[0].contains("no Z retract before the first move"), "{tag}: {:?}", out.warnings);
            let (_, after) = out.program.split_once("Z-2 ").expect("the cut of Op1");
            assert!(!after.lines().skip(1).any(is_move), "{tag}:\n{}", out.program);
        }
    }
}

#[test]
fn a_setup_change_with_no_readable_name_still_stops() {
    let mut recs = op1(Change::Setup, true);
    for r in &mut recs {
        if let Record::Param { name, value } = r
            && name == "SetupChange"
        {
            *value = json!("()");
        }
    }
    recs.extend(op_params("Op2", Change::Setup));
    recs.push(Record::Section { begin: true });
    recs.extend(first_moves(First::RapidLow));
    recs.push(Record::Section { begin: false });
    let out = post(&vmc200(), &recs);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains("G0 G53 Z0 D0\n(SETUP CHANGE - NEXT: UNNAMED SETUP)\nM0\n"),
        "{}",
        out.program
    );
}
