//! #575 acceptance: a probe program reports the deviation it measured on
//! the control before it writes the work offset, in the dialect's own
//! non-stopping message, or writes nothing where the dialect has none.
//! - Tormach PathPilot / LinuxCNC: one `(DEBUG, PROBE <axis> ERROR #19n
//!   <unit>)` per probed axis; the unit word is `IN` in a G20 program and
//!   `MM` in a G21 one. In a set-WCS op it sits after the tolerance test
//!   (inside `#<_task> EQ 1`) and before `G10 L20`. In a Tormach
//!   measure-only op (#6140) each axis's `DEBUG` line sits before its
//!   out-of-tolerance `M2` stop so an out-of-tolerance probe still shows
//!   the measured deviation. Each of those lines is inside its own
//!   `#<_task> EQ 1` test (#6142), so a preview prints no unprobed value.
//! - Fanuc (custom macro B): no non-stopping display exists (#3000 alarms,
//!   #3006 stops), so nothing is added before the `G10 L2`.
//!
//! Provenance: the LinuxCNC G-code reference ("Messages" / "Comments":
//! DEBUG shows like MSG and substitutes #n), Fanuc's published custom
//! macro B documentation (#3000 / #3006); our own fixtures.
//!
//! The streams are recorded (#926): `recorded/inputs/probe_t99_*`,
//! written and guarded by app's `recorded_post_streams` from
//! `motion::probing::probe_cycle` (PathPilot's probe tool 99).
//!
//! Gate map (M4.4): covers assets/posts (tormach + fanuc probe result),
//! post::probe_rec.

use crate::linuxcnc_probe::{self, Config, Stop};
use crate::recorded;

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const MX770: &str = include_str!("../../../../assets/machines/tormach-770mx.mch");

/// A recorded probe stream: the face -Z at (10, 5, 20) or the corner +X+Y
/// at the origin, on tool 99, setting `set_wcs` (0 = G54, 1 = G55, none =
/// measure only).
fn stream(mode: &str, set_wcs: Option<u8>) -> String {
    let set = match set_wcs {
        Some(0) => "g54",
        Some(1) => "g55",
        None => "none",
        Some(n) => panic!("no recorded {mode} setting offset {n}"),
    };
    recorded::input(&format!("probe_t99_{mode}_{set}.cnc"))
}

const FACE: &str = "face";
const CORNER: &str = "corner";
const BORE: &str = "bore";

fn tormach(p: &str, set_wcs: Option<u8>) -> String {
    let m = machine::mirror(&parse_mch(MX770).expect("770MX parses"));
    engine::run_with(TORMACH, &m, &stream(p, set_wcs), &doc_units(&m)).expect("post").program
}

/// A machine with no machine file posts in mm (G21).
fn tormach_mm(p: &str, set_wcs: Option<u8>) -> String {
    engine::run(TORMACH, &serde_json::Value::Null, &stream(p, set_wcs)).expect("post").program
}

fn line_of(prog: &str, text: &str) -> usize {
    prog.lines().position(|l| l == text).unwrap_or_else(|| panic!("no line {text:?}:\n{prog}"))
}

fn line_starting(prog: &str, prefix: &str) -> usize {
    prog.lines().position(|l| l.starts_with(prefix)).unwrap_or_else(|| panic!("no line {prefix:?}..:\n{prog}"))
}

#[test]
fn tormach_face_reports_z_after_its_tolerance_test_and_before_g10() {
    let prog = tormach(FACE, Some(1));
    assert!(prog.starts_with("(Tormach 770MX)\nG20 "), "the 770MX is an inch machine:\n{prog}");
    let report = line_of(&prog, "(DEBUG, PROBE Z ERROR #190 IN)");
    assert_eq!(prog.matches("(DEBUG,").count(), 1, "one report per probed axis:\n{prog}");
    assert!(report > line_of(&prog, "(MSG, PROBE Z OUT OF TOLERANCE)"), "after the tolerance test:\n{prog}");
    assert!(prog.contains("o901 endif\no902 if [#<_task> EQ 1]\n(DEBUG, PROBE Z ERROR #190 IN)\nG10 L20 P2 Z[#5422-#190]\no902 endif\n"), "{prog}");
}

/// The report names the program's unit: a G21 program says MM, so the
/// operator never reads a mm deviation as inches (or the other way round).
#[test]
fn tormach_mm_program_reports_in_mm() {
    let prog = tormach_mm(FACE, Some(1));
    assert!(prog.contains("\nG21 "), "a metric program:\n{prog}");
    assert!(prog.contains("o901 endif\no902 if [#<_task> EQ 1]\n(DEBUG, PROBE Z ERROR #190 MM)\nG10 L20 P2 Z[#5422-#190]\no902 endif\n"), "{prog}");
    assert!(!prog.contains(" IN)"), "no inch word in a G21 program:\n{prog}");
    let both = tormach_mm(CORNER, Some(0));
    assert!(both.contains("(DEBUG, PROBE X ERROR #190 MM)\n"), "{both}");
    assert!(both.contains("(DEBUG, PROBE Y ERROR #191 MM)\n"), "{both}");
}

#[test]
fn tormach_corner_reports_each_axis_before_g10() {
    let prog = tormach(CORNER, Some(0));
    let g10 = line_starting(&prog, "G10 L20 ");
    let x = line_of(&prog, "(DEBUG, PROBE X ERROR #190 IN)");
    let y = line_of(&prog, "(DEBUG, PROBE Y ERROR #191 IN)");
    assert!(x > line_of(&prog, "(MSG, PROBE X OUT OF TOLERANCE)") && x < g10, "{prog}");
    assert!(y > line_of(&prog, "(MSG, PROBE Y OUT OF TOLERANCE)") && y < g10, "{prog}");
    assert_eq!(prog.matches("(DEBUG,").count(), 2, "{prog}");
}

#[test]
fn tormach_measure_only_reports_before_its_stop() {
    let prog = tormach(FACE, None);
    assert!(!prog.contains("G10"), "nothing is set:\n{prog}");
    // #7108: the result is kept in #500 / #501, and the summary of the
    // results so far is shown before the stop. #7106: no stop after the
    // tolerance test; the program runs on.
    assert!(
        prog.contains(
            "#190=[#102-0.7874]\n\
             #500=#102\n\
             #501=#190\n\
             o901 if [#<_task> EQ 1]\n\
             (DEBUG, PROBE Z ERROR #190 IN)\n\
             o901 endif\n\
             o902 if [[#<_task> EQ 1] AND [ABS[#190] GT 0.0197]]\n\
             (DEBUG, SUMMARY OF 1 PROBE RESULT - IN - PROGRAM STOPPED)\n\
             (DEBUG, R1 Probe1 Z NOM 0.7874 MEAS #500 DEV #501 TOL 0.0197 FAIL)\n\
             (MSG, PROBE Z OUT OF TOLERANCE - CHECK DEBUG)\n\
             M2\n\
             o902 endif\n"
        ),
        "{prog}"
    );
    assert!(!prog.lines().any(|l| l == "M0"), "{prog}");
}

/// The per-axis report lines (`DEBUG, PROBE ...`), without the #7108 summary.
fn axis_reports(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).filter(|l| l.starts_with("DEBUG, PROBE ")).collect()
}

#[test]
fn tormach_measure_only_multi_axis_reports_each_axis_before_its_m2() {
    for (prog, unit) in [(tormach(BORE, None), "IN"), (tormach_mm(BORE, None), "MM")] {
        assert!(!prog.contains("G10"), "nothing is set:\n{prog}");
        let dbg_x = line_of(&prog, &format!("(DEBUG, PROBE X ERROR #190 {unit})"));
        let msg_x = line_of(&prog, "(MSG, PROBE X OUT OF TOLERANCE - CHECK DEBUG)");
        let dbg_y = line_of(&prog, &format!("(DEBUG, PROBE Y ERROR #191 {unit})"));
        let msg_y = line_of(&prog, "(MSG, PROBE Y OUT OF TOLERANCE - CHECK DEBUG)");
        assert!(dbg_x < msg_x, "X DEBUG must precede X out-of-tolerance M2:\n{prog}");
        assert!(dbg_y < msg_y, "Y DEBUG must precede Y out-of-tolerance M2:\n{prog}");
    }
}

#[test]
fn tormach_measure_only_out_of_tolerance_shows_debug_before_m2_at_runtime() {
    let prog = tormach(FACE, None);
    let mut cfg = Config { task: true, ..Config::default() };
    cfg.tool_tlo.insert(99, 100.0);

    // Out-of-tolerance shift (+1.0 mm > 0.5 mm tolerance): M2 stops the run,
    // and the DEBUG line has already been emitted so the operator sees the value.
    let oot = linuxcnc_probe::run(&prog, cfg.clone(), &|p| p[2] <= 21.0).expect("eval oot");
    assert_eq!(oot.stop, Stop::M2, "out-of-tolerance must still stop with M2");
    assert_eq!(axis_reports(&oot.debug_lines), vec!["DEBUG, PROBE Z ERROR #190 IN"]);
    assert_eq!(oot.debug_lines.len(), 3, "#7108: and the summary before the stop: {:?}", oot.debug_lines);

    // In-tolerance shift (+0.1 mm <= 0.5 mm tolerance): #7106, runs on to the
    // end. G54 300 mm below machine Z0, so the closing G53 Z0 lifts clear.
    cfg.offsets[0] = [0.0, 0.0, -300.0];
    let ok = linuxcnc_probe::run(&prog, cfg, &|p| p[2] <= -300.0 + 20.1).expect("eval ok");
    assert_eq!(ok.stop, Stop::M30, "in-tolerance runs to the program end, got {:?}", ok.stop);
    assert_eq!(axis_reports(&ok.debug_lines), vec!["DEBUG, PROBE Z ERROR #190 IN"]);
}

/// #6142: the preview interpreter (`#<_task>` 0) probes nothing, so no
/// measure-only `DEBUG` line may run in it.
#[test]
fn tormach_measure_only_debug_lines_are_inside_the_task_test() {
    for prog in [tormach(FACE, None), tormach(BORE, None), tormach_mm(BORE, None)] {
        let lines: Vec<&str> = prog.lines().collect();
        let mut reports = 0;
        for (n, line) in lines.iter().enumerate().filter(|(_, l)| l.starts_with("(DEBUG,")) {
            if !line.starts_with("(DEBUG, PROBE ") {
                // #7108: a summary line sits in a block of several lines,
                // under a test that holds #<_task> EQ 1.
                let test = lines[..n].iter().rposition(|l| l.contains(" if [")).expect("a test");
                assert!(lines[test].contains("[#<_task> EQ 1]"), "{line} has no task test:\n{prog}");
                continue;
            }
            let o = lines[n - 1].strip_suffix(" if [#<_task> EQ 1]");
            let o = o.unwrap_or_else(|| panic!("{line} has no task test:\n{prog}"));
            assert_eq!(lines[n + 1], format!("{o} endif"), "{prog}");
            reports += 1;
        }
        assert!(reports > 0, "a measure-only program reports:\n{prog}");
    }

    let mut cfg = Config::default();
    cfg.tool_tlo.insert(99, 100.0);
    assert!(!cfg.task, "the default is the preview");
    let preview = linuxcnc_probe::run(&tormach(FACE, None), cfg, &|p| p[2] <= 21.0).expect("eval preview");
    assert!(preview.debug_lines.is_empty(), "a preview prints no value: {:?}", preview.debug_lines);
}

/// #6141: PathPilot puts a parameter value into a `DEBUG` comment only. A
/// `MSG` comment shows its text as written, so a `#` in it reads as a value
/// that is not one. No `MSG` line of a measure-only program names a
/// parameter; the value stays on the `DEBUG` lines (#7106: no closing stop
/// by default; `probe_measure_flow` pins the `probeCheckStop` option).
#[test]
fn tormach_measure_only_msg_lines_name_no_parameter() {
    // #6143: a Bore or Boss also reports its X and Y diameter error on its
    // own `DEBUG` lines.
    for (prog, axes, sizes) in [(tormach(FACE, None), 1, 0), (tormach(BORE, None), 2, 2), (tormach_mm(BORE, None), 2, 2)] {
        let msg: Vec<&str> = prog.lines().filter(|l| l.starts_with("(MSG,")).collect();
        let tol = msg.iter().filter(|l| l.contains("OUT OF TOLERANCE")).count();
        assert_eq!(tol, axes, "one MSG for each tolerance test:\n{prog}");
        for line in &msg {
            assert!(!line.contains('#'), "a MSG puts in no parameter value: {line}\n{prog}");
        }
        let debug: Vec<&str> = prog.lines().filter(|l| l.starts_with("(DEBUG, PROBE ")).collect();
        let dia = debug.iter().filter(|l| l.contains(" DIA ERROR #")).count();
        assert_eq!(debug.len() - dia, axes, "the value stays on the DEBUG lines:\n{prog}");
        assert_eq!(dia, sizes, "each diameter error is on a DEBUG line:\n{prog}");
    }
}

#[test]
fn fanuc_has_no_non_stopping_message_so_writes_no_report() {
    let out = engine::run(FANUC, &serde_json::Value::Null, &stream(CORNER, Some(0))).expect("post");
    let prog = out.program;
    let g10 = line_starting(&prog, "G10 L2 ");
    let y_test = line_starting(&prog, "IF[ABS[#191]GT");
    assert_eq!(g10, y_test + 1, "the offset write follows the last tolerance test directly:\n{prog}");
    assert!(!prog.contains("DEBUG") && !prog.contains("#3006"), "no report and no stop on a good probe:\n{prog}");
}

/// #902: the program's unit is the document's, never the machine file's.
/// These runs on an inch machine file stand for the inch document they
/// posted before #902 (the file's own unit, through either door).
fn doc_units(m: &serde_json::Value) -> serde_json::Value {
    let word = m
        .get("units")
        .and_then(serde_json::Value::as_str)
        .or_else(|| m.pointer("/kinematics/default/units/length").and_then(serde_json::Value::as_str));
    let inch = matches!(word, Some("inch" | "inches"));
    serde_json::json!({ "Units": if inch { "inch" } else { "mm" } })
}
