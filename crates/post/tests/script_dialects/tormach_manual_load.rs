//! #7127: a tool marked "manual load" (a wired touch probe) never goes
//! through the tool changer: no `Tn M6` for it, a load stop before its
//! first operation and an unload stop after its last.
//! Provenance: issue #7127 and our recorded probe stream fixture.
//! Gate map: covers assets/posts/tormach.cps, camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};

const POST: &str = include_str!("../../../../assets/posts/tormach.cps");
const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const MACHINE: &str = include_str!("../../../../assets/machines/tormach-770mx.mch");
const PROBE: &str = include_str!("../recorded/inputs/probe_t99_bore_none.cnc");
const DRILL: &str = "PARAM SpindleSpeed 1500\nTOOL 4 DRILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nENDSECTION\n";

fn run(post: &str, stream: &str) -> engine::PostOutput {
    let mch = parse_mch(MACHINE).expect("machine");
    engine::run(post, &machine::mirror(&mch), stream).expect("post")
}

fn post(stream: &str) -> String {
    let out = run(POST, stream);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

/// The recorded probe op, its tool marked manual load.
fn manual_probe() -> String {
    PROBE.replace("TOOL 99 PROBE-4", "PARAM ToolManualLoad 1\nTOOL 99 PROBE-4")
}

fn count(program: &str, line: &str) -> usize {
    program.lines().filter(|l| *l == line).count()
}

fn at(program: &str, line: &str) -> usize {
    program.lines().position(|l| l == line).unwrap_or_else(|| panic!("{line} missing:\n{program}"))
}

const LOAD: &str = "(MSG, LOAD T99 PROBE-4 BY HAND - NO TOOL CHANGE)";
const UNLOAD: &str = "(MSG, REMOVE T99 PROBE-4 BY HAND)";

#[test]
fn a_manual_probe_gets_one_load_stop_and_one_unload_stop_and_no_m6() {
    let program = post(&format!("{}{}", manual_probe(), manual_probe()));
    assert_eq!(count(&program, "T99 M6"), 0, "no tool change for a manual tool:\n{program}");
    assert_eq!(count(&program, LOAD), 1, "{program}");
    assert_eq!(count(&program, UNLOAD), 1, "{program}");
    let lines: Vec<_> = program.lines().collect();
    let load = at(&program, LOAD);
    assert_eq!(lines[load + 1], "M0", "{program}");
    assert_eq!(lines[load - 1], "M5", "the spindle stops before the hand load:\n{program}");
    // Each op still applies the probe's length offset.
    assert_eq!(count(&program, "G43 H99"), 2, "{program}");
    assert!(load < at(&program, "G43 H99"), "{program}");
    // The unload stop is after the last probe move and before M30.
    let unload = at(&program, UNLOAD);
    assert_eq!(lines[unload + 1], "M0", "{program}");
    assert_eq!(lines[unload + 2], "M30", "{program}");
    // One trip to the operator's G30 spot, for the load only.
    assert_eq!(count(&program, "G30"), 1, "{program}");
}

#[test]
fn the_next_changer_tool_comes_after_the_unload_stop() {
    let program = post(&format!("{}{DRILL}", manual_probe()));
    assert_eq!(count(&program, "T99 M6"), 0, "{program}");
    let unload = at(&program, UNLOAD);
    let change = at(&program, "T4 M6");
    assert!(unload < change, "{program}");
    assert_eq!(program.lines().nth(unload + 1), Some("M0"), "{program}");
    assert_eq!(count(&program, UNLOAD), 1, "{program}");
}

#[test]
fn a_changer_tool_before_the_manual_tool_still_changes() {
    let program = post(&format!("{DRILL}{}", manual_probe()));
    assert_eq!(count(&program, "T4 M6"), 1, "{program}");
    assert_eq!(count(&program, "T99 M6"), 0, "{program}");
    assert!(at(&program, "T4 M6") < at(&program, LOAD), "{program}");
}

#[test]
fn an_unmarked_probe_still_changes_by_m6() {
    let program = post(PROBE);
    assert_eq!(count(&program, "T99 M6"), 1, "{program}");
    assert_eq!(count(&program, LOAD), 0, "{program}");
}

#[test]
fn a_post_that_does_not_declare_manual_load_tools_refuses_by_name() {
    let mch = parse_mch(MACHINE).expect("machine");
    let marked = DRILL.replace("TOOL 4", "PARAM ToolManualLoad 1\nTOOL 4");
    let why = match engine::run(FANUC, &machine::mirror(&mch), &marked) {
        Ok(out) => out.warnings.join("\n"),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("loaded by hand") && why.contains("manualLoadTools"), "{why}");
}
