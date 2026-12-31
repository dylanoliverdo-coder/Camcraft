//! #7144: LinuxCNC post declares `manualLoadTools = true` so a tool marked
//! "manual load" (e.g., a wired touch probe) never goes through the tool
//! changer: no `Tn M6` for it, a `(MSG, LOAD ...)` + `M0` stop before its
//! first operation, and a `(MSG, REMOVE ...)` + `M0` stop after its last.
//! #9867: Z goes up before each of the two stops, or the post refuses the
//! tool by name (Retract None states no height) and writes no stop.
//! Provenance: issues #7144 and #9867, LinuxCNC G-code reference ("Messages", "M0"),
//! and our recorded probe stream fixture.
//! Gate map: covers assets/posts/linuxcnc.cps, camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::json;

const POST: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const MACHINE: &str = include_str!("../../../../assets/machines/3axis-vmc.mch");
const PROBE: &str = include_str!("../recorded/inputs/probe_t99_bore_none.cnc");
const DRILL: &str = "PARAM SpindleSpeed 1500\nTOOL 4 DRILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nENDSECTION\n";

fn post(stream: &str) -> String {
    post_with(stream, &json!({ "retractMode": "g28" }))
}

fn post_with(stream: &str, options: &serde_json::Value) -> String {
    let mch = parse_mch(MACHINE).expect("machine");
    let out = engine::run_with(POST, &machine::mirror(&mch), stream, options).expect("post");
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
    assert!(unload < at(&program, "M30"), "{program}");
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

/// #7615 review: with `writeToolLength` off the M6 remap applies each
/// changer tool's length, but a hand-loaded tool gets no M6, so no remap
/// runs for it. Its own G43 H must come before its first probe move, or it
/// moves on the previous tool's length.
#[test]
fn a_manual_tool_applies_its_length_when_the_remap_does() {
    let options = json!({ "retractMode": "g28", "writeToolLength": false });
    let program = post_with(&format!("{DRILL}{}", manual_probe()), &options);
    assert_eq!(count(&program, "T4 M6"), 1, "{program}");
    assert_eq!(count(&program, "G43 H4"), 0, "the remap applies T4's length:\n{program}");
    let load = at(&program, LOAD);
    let g43 = at(&program, "G43 H99");
    assert!(load < g43, "{program}");
    let first_probe = program
        .lines()
        .position(|l| l.starts_with("G38."))
        .unwrap_or_else(|| panic!("no probe move:\n{program}"));
    assert!(g43 < first_probe, "the probe moves on its own length:\n{program}");
}

#[test]
fn an_unmarked_probe_still_changes_by_m6() {
    let program = post(PROBE);
    assert_eq!(count(&program, "T99 M6"), 1, "{program}");
    assert_eq!(count(&program, LOAD), 0, "{program}");
}

/// The machine states `safe_z` as its safe Z, or states none.
fn run(stream: &str, mode: &str, safe_z: Option<f64>) -> engine::PostOutput {
    let mut m = machine::mirror(&parse_mch(MACHINE).expect("machine"));
    m["safeRetractZ"] = json!(safe_z);
    engine::run_with(POST, &m, stream, &json!({ "retractMode": mode })).expect("post")
}

/// The hand-loaded tool alone, and between two changer tools.
fn hand_loaded_jobs() -> [String; 2] {
    [manual_probe(), format!("{DRILL}{}{DRILL}", manual_probe())]
}

const HAND_HEADER: &str = "(A TOOL LOADED BY HAND GETS NO M6 - REFUSED WITH NO RETRACT)";

#[test]
fn retract_none_refuses_a_hand_loaded_tool_by_name_in_and_out() {
    for stream in hand_loaded_jobs() {
        let out = run(&stream, "none", Some(150.0));
        let program = &out.program;
        assert_eq!(out.warnings.len(), 1, "one refusal: {:?}\n{program}", out.warnings);
        for part in ["T99 PROBE-4", "loaded by hand", "put it in", "take it out", "Retract option None", "G53, G28 or G30"] {
            assert!(out.warnings[0].contains(part), "{part}: {:?}", out.warnings);
        }
        assert!(!program.contains("PROBE-4 BY HAND"), "no call for a hand:\n{program}");
        assert_eq!(count(program, "M0"), 0, "no stop with the tool low:\n{program}");
        assert_eq!(count(program, "T99 M6"), 0, "and never the changer:\n{program}");
        assert_eq!(count(program, HAND_HEADER), 1, "the header says it:\n{program}");
        assert!(at(program, HAND_HEADER) < at(program, "M5"), "{program}");
    }
}

#[test]
fn each_hand_loaded_tool_is_refused_one_time() {
    let second = DRILL.replace("TOOL 4 DRILL", "PARAM ToolManualLoad 1\nTOOL 4 DRILL");
    // The probe comes back after the drill.
    let out = run(&format!("{}{second}{}", manual_probe(), manual_probe()), "none", Some(150.0));
    assert_eq!(out.warnings.len(), 2, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("T99 PROBE-4") && out.warnings[1].contains("T4 DRILL"), "{:?}", out.warnings);
    assert_eq!(count(&out.program, "M0"), 0, "{}", out.program);
}

#[test]
fn each_other_retract_lifts_z_before_each_stop_for_a_hand() {
    let modes: [(&str, &[&str]); 3] =
        [("g28", &["G91 G28 Z0", "G90"]), ("g30", &["G91 G30 Z0", "G90"]), ("g53", &["G53 G0 Z150"])];
    for (mode, lift) in modes {
        for stream in hand_loaded_jobs() {
            let out = run(&stream, mode, Some(150.0));
            assert!(out.warnings.is_empty(), "{mode}: {:?}", out.warnings);
            let program = &out.program;
            let lines: Vec<_> = program.lines().collect();
            let (load, unload) = (at(program, LOAD), at(program, UNLOAD));
            assert_eq!(lines[load - 1], "M5", "{mode}:\n{program}");
            assert_eq!(&lines[load - 1 - lift.len()..load - 1], lift, "{mode}: Z up, then the load stop\n{program}");
            assert_eq!(&lines[unload - lift.len()..unload], lift, "{mode}: Z up, then the unload stop\n{program}");
            assert_eq!([lines[load + 1], lines[unload + 1]], ["M0", "M0"], "{mode}:\n{program}");
            assert!(!program.contains(HAND_HEADER), "{mode}:\n{program}");
        }
    }
}

/// G53 on a machine that states no safe Z is refused, and the script does
/// not call for a hand after that refusal.
#[test]
fn no_safe_z_writes_no_stop_for_a_hand() {
    for stream in hand_loaded_jobs() {
        let out = run(&stream, "g53", None);
        assert!(out.warnings.iter().any(|w| w.contains("safe Z retract")), "{:?}", out.warnings);
        assert!(!out.program.contains("BY HAND"), "{}", out.program);
        assert_eq!(count(&out.program, "M0"), 0, "{}", out.program);
    }
}

/// The program that the post wrote before #9867, line for line.
#[test]
fn retract_none_with_no_hand_loaded_tool_is_not_changed() {
    let out = run(&format!("{DRILL}{}", DRILL.replace("TOOL 4 DRILL", "TOOL 5 EM6")), "none", Some(150.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(out.program.lines().collect::<Vec<_>>(), NONE_BEFORE, "{}", out.program);
}

const NONE_BEFORE: &[&str] = &[
    "(unknown)",
    "G21 G17 G90 G91.1 G94 G40 G49 G80 G92.1 G97",
    "G64 P0.025",
    "(NO RETRACT WRITTEN - THE CONTROL MOVES Z AT M6)",
    "G17 G90 G54 G40 G49 G80",
    "(T4 DRILL)",
    "T4 M6",
    "G43 H4",
    "S1500 M3",
    "G0 Z25.4",
    "G0 X20 Y10",
    "G0 X20 Y10 Z2",
    "M5",
    "G17 G90 G54 G40 G49 G80",
    "(T5 EM6)",
    "T5 M6",
    "G43 H5",
    "S1500 M3",
    "G0 Z25.4",
    "G0 X20 Y10",
    "G0 X20 Y10 Z2",
    "M5",
    "M30",
];
