//! #4372: the #4341 law for Haas. A later section's preamble cancels the
//! length offset (G49) and then changes the tool (T M6). Z goes up by the
//! post's `safeRetract` method first, once, and never on the first
//! section; a Go home or a setup-change stop that already lifted Z is not
//! followed by a second lift. Tormach and LinuxCNC are recorded as not
//! affected (`docs/decisions/4372-retract-before-g49.md`): a G49 block is
//! no motion there, and Z goes up before each tool change and before the
//! first X/Y move; the last test keeps that order.
//! Provenance: our synthetic streams; the posts' own retract options.

use super::{machine, read, words};
use camcraft_post::cl::{MoveKind, PathBuilder};
use camcraft_post::geometry::Point3;
use camcraft_post::post::{AfterOperation, Dump, cnc, dump, engine};
use serde_json::{Value, json};

/// Two operations on two tools (or the same tool twice), ending at Z25.
fn two_tools(second_tool: u32, after: AfterOperation) -> Vec<cnc::Record> {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 25.0));
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 25.0), None);
    b.push(MoveKind::Feed, Point3::new(10.0, 10.0, 10.0), Some(300.0));
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 25.0), None);
    let path = b.finish();
    let mut all = Vec::new();
    for (op, tool) in [("Cut1", 1), ("Cut2", second_tool)] {
        let d = Dump {
            op_name: op, tool_number: tool, tool_name: "EM6", tool_kind: "flat",
            tool_diameter: 6.0, rpm: 3000.0, clearance_z: 25.0, retract_z: 25.0,
            stock_top_z: 20.0, origin: [0.0, 0.0, 5.0],
            after: if op == "Cut1" { after } else { AfterOperation::default() },
            ..Default::default()
        };
        all.extend(dump(&path, &d));
    }
    all
}

fn lines(stem: &str, options: &Value, r: &[cnc::Record]) -> Vec<Vec<String>> {
    let out = engine::run_with(&read(&format!("assets/posts/{stem}.cps")), &machine(), &cnc::serialize(r), options)
        .expect("post runs");
    assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
    out.program.lines().map(|l| words(l).into_iter().map(str::to_string).collect())
        .filter(|w: &Vec<String>| !w.is_empty()).collect()
}

fn has(line: &[String], expected: &[&str]) -> bool {
    expected.iter().all(|e| line.iter().any(|w| w == e))
}

/// The line numbers of the section preambles' safe blocks (G49 and the
/// work offset; a program header's G49 names no work offset).
fn preambles(all: &[Vec<String>]) -> Vec<usize> {
    all.iter().enumerate().filter(|(_, w)| has(w, &["G49", "G80", "G54"])).map(|(i, _)| i).collect()
}

/// The lines from the first section's spindle stop to the second preamble's G49.
fn change_gap(stem: &str, all: &[Vec<String>]) -> Vec<Vec<String>> {
    let g49 = preambles(all);
    assert_eq!(g49.len(), 2, "{stem}: one preamble G49 per section: {all:?}");
    let stop = all[..g49[1]].iter().rposition(|w| has(w, &["M5"])).expect("first section's spindle stop");
    all[stop..=g49[1]].to_vec()
}

/// The words of a Z lift: G91 G28 Z0, or G53 to the machine's stated safe
/// Z (150 here). A comment line (Tormach's header note of its safe
/// retract) is no lift.
fn is_lift(w: &[String]) -> bool {
    if w.first().is_some_and(|v| v.starts_with('(')) { return false; }
    has(w, &["G91", "G28", "Z0"]) || (has(w, &["G53"]) && w.iter().any(|v| v.starts_with("Z150")))
}

fn pin_haas(options: &Value, second_tool: u32) {
    let all = lines("haas", options, &two_tools(second_tool, AfterOperation::None));
    let gap = change_gap("haas", &all);
    let lifts: Vec<usize> = gap.iter().enumerate().filter(|(_, w)| is_lift(w)).map(|(i, _)| i).collect();
    assert_eq!(lifts.len(), 1, "{options}: one Z lift before the second G49: {gap:?}");
    assert!(lifts[0] < gap.len() - 1, "the lift comes before the G49: {gap:?}");
    for w in &gap {
        assert!(!w.iter().any(|v| v.starts_with('X') || v.starts_with('Y')), "Z only: {gap:?}");
    }
    let g49 = preambles(&all)[1];
    if second_tool != 1 {
        // The tool change follows the lift and the G49 (none for a repeated tool).
        let t = format!("T{second_tool}");
        assert!(all[g49..].iter().any(|w| has(w, &[t.as_str(), "M6"])), "T M6 after the lift and the G49: {all:?}");
    }
    let first = preambles(&all)[0];
    assert!(!all[..first].iter().any(|w| is_lift(w)), "no lift before the first section: {all:?}");
}

#[test]
fn haas_lifts_z_before_a_second_tool_g49() {
    pin_haas(&Value::Null, 2);
    pin_haas(&json!({ "safeRetract": "G53" }), 2);
}

#[test]
fn haas_lifts_z_before_the_same_tool_called_again() {
    pin_haas(&Value::Null, 1);
}

/// A Go home or a setup-change stop already lifted Z: no second lift.
#[test]
fn haas_does_not_lift_twice_after_a_setup_change_stop_or_a_trip_home() {
    let mut r = two_tools(2, AfterOperation::ProgramStop);
    r.insert(0, cnc::Record::Param { name: "SetupChange".into(), value: json!("Flip B") });
    let all = lines("haas", &Value::Null, &r);
    let gap = change_gap("haas", &all);
    assert_eq!(gap.iter().filter(|w| is_lift(w)).count(), 1, "one Z lift only: {gap:?}");
    let lift = gap.iter().position(|w| is_lift(w)).expect("lift");
    let stop = gap.iter().position(|w| has(w, &["M0"])).expect("stop");
    assert!(lift < stop, "Z up before the operator stop: {gap:?}");

    let all = lines("haas", &Value::Null, &two_tools(2, AfterOperation::GoHome));
    let gap = change_gap("haas", &all);
    assert_eq!(gap.iter().filter(|w| has(w, &["G91", "G28", "Z0"])).count(), 1, "one Z lift only: {gap:?}");
    assert!(gap.iter().any(|w| has(w, &["G28", "X0", "Y0"])), "the home ask still homes X Y: {gap:?}");
}

/// Tormach and LinuxCNC (not affected, see the module note): between the
/// second preamble's G49 and its T M6, Z goes up before the M6, and no
/// X/Y move comes between the first section's end and that M6.
#[test]
fn tormach_and_linuxcnc_lift_z_before_the_second_m6() {
    for stem in ["tormach", "linuxcnc"] {
        let all = lines(stem, &Value::Null, &two_tools(2, AfterOperation::None));
        let g49 = preambles(&all);
        assert_eq!(g49.len(), 2, "{stem}: {all:?}");
        let m6 = all.iter().skip(g49[1]).position(|w| has(w, &["M6"])).map(|i| i + g49[1]).expect("second M6");
        assert!(all[g49[1]..m6].iter().any(|w| is_lift(w)), "{stem}: Z up before the M6: {all:?}");
        let stop = all[..g49[1]].iter().rposition(|w| has(w, &["M5"])).expect("first section's spindle stop");
        for w in &all[stop..m6] {
            assert!(!w.iter().any(|v| v.starts_with('X') || v.starts_with('Y')), "{stem}: Z only: {all:?}");
        }
    }
}
