//! #7106 acceptance: a measure-only probe program on the Tormach PathPilot
//! and LinuxCNC posts runs on when each result is in tolerance, and two
//! probe operations with the same probe share one tool change.
//! - In tolerance: no `M0` after the operation. The values are on the
//!   `DEBUG` lines, which show without a stop.
//! - Out of tolerance: the `(MSG, ..)` and `M2` stop stays (Prime
//!   Directive: the operator sees it and the program does not run on).
//! - A measure-only operation writes no tool change before the next
//!   operation that uses the same probe. An operation with a different tool
//!   still changes the tool before its spindle starts.
//! - The post option `probeCheckStop` (default off) gives the old flow
//!   back: the closing `(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)` and
//!   `M0`, after which the next operation changes the tool again.
//!
//! Provenance: the LinuxCNC G-code reference ("Messages" / "Comments":
//! DEBUG shows its text without a stop; M0 / M2); a 770MX report of 14
//! stops for 14 measure-only operations (#7106); our own fixtures.
//!
//! Gate map (M4.4): covers assets/posts (tormach + linuxcnc measure-only
//! probe flow).

use crate::linuxcnc_probe::{self, Config, Stop};
use crate::recorded;

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const LINUXCNC: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const MX770: &str = include_str!("../../../../assets/machines/tormach-770mx.mch");

/// The recorded measure-only face probe (tool 99, face -Z at Z20, 0.5 mm
/// tolerance), `ops` times in a row, each as its own operation.
fn faces(ops: usize) -> String {
    let one = recorded::input("probe_t99_face_none.cnc");
    let (head, body) = one.split_once('\n').expect("a header line");
    let mut s = format!("{head}\n");
    for n in 1..=ops {
        s.push_str(&body.replace("PARAM OperationName Probe1", &format!("PARAM OperationName Probe{n}")));
    }
    s
}

fn tormach(stream: &str, opts: &Value) -> String {
    let m = machine::mirror(&parse_mch(MX770).expect("770MX parses"));
    let mut o = json!({ "Units": "inch" });
    if let (Some(dst), Some(src)) = (o.as_object_mut(), opts.as_object()) {
        dst.extend(src.clone());
    }
    engine::run_with(TORMACH, &m, stream, &o).expect("post").program
}

fn linuxcnc(stream: &str, opts: &Value) -> String {
    let mut o = json!({ "retractMode": "g28" });
    if let (Some(dst), Some(src)) = (o.as_object_mut(), opts.as_object()) {
        dst.extend(src.clone());
    }
    engine::run_with(LINUXCNC, &Value::Null, stream, &o).expect("post").program
}

fn both(stream: &str, opts: &Value) -> [(&'static str, String); 2] {
    [("tormach", tormach(stream, opts)), ("linuxcnc", linuxcnc(stream, opts))]
}

fn stops(prog: &str) -> usize {
    prog.lines().filter(|l| *l == "M0").count()
}

#[test]
fn measure_only_in_tolerance_writes_no_stop() {
    for (post, prog) in both(&faces(1), &json!({})) {
        assert_eq!(stops(&prog), 0, "{post}: no M0 after a measure-only probe:\n{prog}");
        assert!(!prog.contains("CHECK PROBE RESULT"), "{post}: no stop message:\n{prog}");
        // The out-of-tolerance stop stays.
        assert!(prog.contains(" OUT OF TOLERANCE - CHECK DEBUG)\nM2\n") || prog.contains(" OUT OF TOLERANCE)\nM2\n"), "{post}:\n{prog}");
        assert!(prog.contains("(DEBUG, PROBE Z ERROR #190 "), "{post}: the value is shown:\n{prog}");
    }
}

#[test]
fn measure_only_runs_on_in_tolerance_and_stops_out_of_tolerance() {
    for (post, prog) in both(&faces(2), &json!({})) {
        // G54 300 mm below machine Z0, as on a machine whose Z0 is the top
        // of travel: the program's closing G53 Z0 lifts clear of the part.
        let g54_z = -300.0;
        let mut cfg = Config { task: true, ..Config::default() };
        cfg.offsets[0] = [0.0, 0.0, g54_z];
        cfg.tool_tlo.insert(99, 100.0);
        // +1.0 mm past the 0.5 mm tolerance: M2 ends the program after the
        // first operation's DEBUG line.
        let oot = linuxcnc_probe::run(&prog, cfg.clone(), &|p| p[2] <= g54_z + 21.0).expect("eval oot");
        assert_eq!(oot.stop, Stop::M2, "{post}: out of tolerance still stops:\n{prog}");
        // #7108: the per-operation lines only; the summary lines follow.
        assert_eq!(probe_lines(&oot.debug_lines), 1, "{post}: {:?}", oot.debug_lines);
        // +0.1 mm: both operations run to the program end without a halt.
        let ok = linuxcnc_probe::run(&prog, cfg, &|p| p[2] <= g54_z + 20.1).expect("eval ok");
        assert_eq!(ok.stop, Stop::M30, "{post}: in tolerance runs to the end:\n{prog}");
        assert_eq!(probe_lines(&ok.debug_lines), 2, "{post}: each operation shows its value: {:?}", ok.debug_lines);
    }
}

/// The per-operation report lines (`DEBUG, PROBE ...`), without the #7108
/// summary.
fn probe_lines(lines: &[String]) -> usize {
    lines.iter().filter(|l| l.starts_with("DEBUG, PROBE ")).count()
}

#[test]
fn consecutive_probe_operations_share_one_tool_change() {
    for (post, prog) in both(&faces(3), &json!({})) {
        assert_eq!(prog.matches("T99 M6").count(), 1, "{post}: one tool change for three probe operations:\n{prog}");
        assert_eq!(prog.matches("(DEBUG, PROBE Z ERROR #190 ").count(), 3, "{post}:\n{prog}");
    }
}

#[test]
fn probe_check_stop_option_keeps_the_old_stop() {
    for (post, prog) in both(&faces(2), &json!({ "probeCheckStop": true })) {
        assert_eq!(
            prog.matches("(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)\nM0\n").count(),
            2,
            "{post}: a stop after each operation:\n{prog}"
        );
        // The operator may take the probe out at the stop, so the next
        // operation loads it again.
        assert_eq!(prog.matches("T99 M6").count(), 2, "{post}:\n{prog}");
    }
}

/// A cutting operation with a different tool after a kept probe: a T4
/// drill section, in the same form as `tormach_manual_load.rs`.
const DRILL: &str =
    "PARAM SpindleSpeed 1500\nTOOL 4 DRILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nENDSECTION\n";

/// The probe stays loaded after a measure-only operation, but the next
/// operation with a different tool must change the tool before its spindle
/// starts: `T4 M6` after the probe's `M5` and before the first `M3`, with
/// and without `probeCheckStop`.
#[test]
fn a_cut_after_a_kept_probe_changes_the_tool_before_the_spindle_starts() {
    let stream = format!("{}{DRILL}", faces(1));
    for opts in [json!({}), json!({ "probeCheckStop": true })] {
        for (post, prog) in both(&stream, &opts) {
            let lines: Vec<&str> = prog.lines().collect();
            let probe = lines.iter().position(|l| l.contains("T99 M6")).unwrap_or_else(|| panic!("{post} {opts}: probe load:\n{prog}"));
            let change = lines.iter().position(|l| l.contains("T4 M6")).unwrap_or_else(|| panic!("{post} {opts}: T4 change:\n{prog}"));
            let first_m3 = lines.iter().position(|l| l.split_whitespace().any(|w| w == "M3")).unwrap_or_else(|| panic!("{post} {opts}: spindle start:\n{prog}"));
            let probe_m5 = lines[probe..change].iter().any(|l| l.split_whitespace().any(|w| w == "M5"));
            assert!(probe < change, "{post} {opts}: probe first:\n{prog}");
            assert!(probe_m5, "{post} {opts}: the probe's M5 before the T4 change:\n{prog}");
            assert!(change < first_m3, "{post} {opts}: T4 M6 before the first M3, no spindle start with the probe in:\n{prog}");
        }
    }
}
