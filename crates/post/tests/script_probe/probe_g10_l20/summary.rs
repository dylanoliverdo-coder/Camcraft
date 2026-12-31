//! #7108 acceptance: a program of measure-only probes on `tormach.cps` and
//! `linuxcnc.cps` ends with a summary of its results - one `DEBUG` line per
//! result with the operation, the axis, the nominal and measured trip, the
//! deviation, the tolerance and PASS or FAIL - before `M30`, and before the
//! `M2` of an out-of-tolerance stop. Option `probeLogFile` writes the same
//! lines to a file (`LOGOPEN` / `LOG` / `LOGCLOSE`). Each value is written
//! only inside a `#<_task> EQ 1` test, never in the preview. A child module
//! of `probe_g10_l20`: it uses that module's posting helpers and controller
//! model.
//!
//! Provenance: LinuxCNC G-code reference (`#<_task>`, `DEBUG`, `LOGOPEN`,
//! `LOG`, `LOGCLOSE` comments, numbered parameters, `o-word if`); our own
//! fixtures.
//!
//! Gate map (M4.4): covers `assets/posts/tormach.cps`,
//! `assets/posts/linuxcnc.cps`.

use super::*;

/// The probe tolerance of the recorded inputs, mm.
const TOL: f64 = 0.5;
const LOG: &str = "probe-results.txt";

/// Three measure-only operations, four results: a face (Z), a bore (X and
/// Y centre) and the face again. The bore's shape also holds the face at
/// Z20 at (10, 5).
fn three_probes() -> String {
    let body = |file: &str, name: &str| -> String {
        recorded::input(file)
            .lines()
            .skip(1)
            .map(|l| if l.starts_with("PARAM OperationName ") { format!("PARAM OperationName {name}") } else { l.to_owned() })
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "; HSMW-CNC v1\n{}\n{}\n{}\n",
        body("probe_t99_face_none.cnc", "Top face"),
        body("probe_t99_bore_none.cnc", "Bore #1"),
        body("probe_t99_face_none.cnc", "Top face again")
    )
}

fn shape() -> Shape {
    Shape::Bore([30.0, 30.0, 20.0], 10.0)
}

/// The axis of each result, in program order.
const AXES: [usize; 4] = [2, 0, 1, 2];

fn program(cps: &str, log: bool) -> String {
    let mut opts = json!({ "retractMode": "g28" });
    if log {
        opts["probeLogFile"] = json!(LOG);
    }
    post(cps, &three_probes(), &opts)
}

/// The operator resumes each probe check (`M0`): the model halts on one.
fn resumed(prog: &str) -> String {
    prog.replace("\nM0\n", "\n")
}

fn summary(run: &linuxcnc_probe::Run) -> Vec<&str> {
    let from = run.debug_lines.iter().position(|l| l.starts_with("DEBUG, SUMMARY OF ")).unwrap_or(run.debug_lines.len());
    run.debug_lines[from..].iter().map(String::as_str).collect()
}

/// Reads the golden `crates/post/tests/golden/probe_summary/<name>.nc`, or
/// writes it with WRITE_GOLDEN set.
fn golden(name: &str, text: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/probe_summary").join(format!("{name}.nc"));
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("golden dir")).expect("create the golden dir");
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read golden {}: {e}; create it with WRITE_GOLDEN=1", path.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale; regenerate with WRITE_GOLDEN=1", path.display());
}

#[test]
fn three_measure_only_probes_post_to_their_goldens() {
    golden("tormach", &program(TORMACH, false));
    golden("tormach_log", &program(TORMACH, true));
    golden("linuxcnc", &program(LINUXCNC, false));
    golden("linuxcnc_log", &program(LINUXCNC, true));
}

/// In tolerance: the run reaches `M30` and its last DEBUG lines are the
/// summary, each result PASS, each measured trip and deviation kept in
/// `#500..`. In the preview no summary line runs.
#[test]
fn in_tolerance_the_program_ends_with_a_passing_summary() {
    for (name, cps) in [("tormach", TORMACH), ("linuxcnc", LINUXCNC)] {
        let prog = resumed(&program(cps, false));
        let run = eval(&prog, &shape(), base_config(true, [0.0; 3]), SHIFT);
        assert_eq!(run.stop, Stop::M30, "{name}:\n{prog}");
        let lines = summary(&run);
        assert_eq!(lines.len(), 5, "{name}: a title and four results: {lines:?}");
        assert_eq!(lines[0], "DEBUG, SUMMARY OF 4 PROBE RESULTS - MM", "{name}");
        let want = [("Top face", "Z"), ("Bore 1", "X"), ("Bore 1", "Y"), ("Top face again", "Z")];
        for (r, (op, axis)) in want.iter().enumerate() {
            let m = 500 + 2 * r;
            let line = format!("DEBUG, R{} {op} {axis} NOM ", r + 1);
            assert!(lines[r + 1].starts_with(&line), "{name}: {:?} wants {line:?}", lines[r + 1]);
            assert!(lines[r + 1].ends_with(&format!(" MEAS #{m} DEV #{} TOL 0.5 PASS", m + 1)), "{name}: {:?}", lines[r + 1]);
            let nom: f64 = lines[r + 1][line.len()..].split(' ').next().and_then(|v| v.parse().ok()).expect("nominal");
            let (meas, dev) = (run.vars[&(m as u32)], run.vars[&(m as u32 + 1)]);
            assert!((dev - SHIFT[AXES[r]]).abs() < 0.01, "{name} R{}: deviation {dev} reads the shift", r + 1);
            assert!((meas - nom - dev).abs() < 1e-9, "{name} R{}: measured {meas} = nominal {nom} + deviation {dev}", r + 1);
        }

        let preview = eval(&prog, &shape(), base_config(false, [0.0; 3]), SHIFT);
        assert_eq!(preview.stop, Stop::M30, "{name}: the preview runs to the end");
        assert!(preview.debug_lines.is_empty(), "{name}: no value in the preview: {:?}", preview.debug_lines);
    }
}

/// Out of tolerance: the bore's X centre is 1 mm off. The program stops on
/// the `M2` of that result, and the summary before it lists the face (PASS)
/// and the bore X (FAIL), not the results that were not measured.
#[test]
fn out_of_tolerance_the_stop_shows_the_summary_with_the_failing_result() {
    for (name, cps) in [("tormach", TORMACH), ("linuxcnc", LINUXCNC)] {
        let prog = resumed(&program(cps, false));
        let run = eval(&prog, &shape(), base_config(true, [0.0; 3]), [1.0, 0.0, 0.0]);
        assert_eq!(run.stop, Stop::M2, "{name}:\n{prog}");
        let lines = summary(&run);
        assert_eq!(lines.len(), 3, "{name}: {lines:?}");
        assert_eq!(lines[0], "DEBUG, SUMMARY OF 2 PROBE RESULTS - MM - PROGRAM STOPPED", "{name}");
        assert!(lines[1].starts_with("DEBUG, R1 Top face Z NOM ") && lines[1].ends_with(" PASS"), "{name}: {lines:?}");
        assert!(lines[2].starts_with("DEBUG, R2 Bore 1 X NOM ") && lines[2].ends_with(&format!(" TOL {TOL} FAIL")), "{name}: {lines:?}");
        assert!((run.vars[&503] - 1.0).abs() < 0.01, "{name}: the failing deviation is kept: {}", run.vars[&503]);
    }
}

/// `probeLogFile`: the header names the file, and each summary is written
/// again between `LOGOPEN` and `LOGCLOSE` as `LOG` lines with the same text
/// as its DEBUG lines, inside the same `#<_task>` test.
#[test]
fn the_log_option_writes_the_same_lines_to_a_file() {
    for (name, cps) in [("tormach", TORMACH), ("linuxcnc", LINUXCNC)] {
        let prog = program(cps, true);
        assert!(prog.contains(&format!("(PROBE RESULTS ARE ALSO LOGGED TO FILE {LOG})\n")), "{name}:\n{prog}");
        assert!(!program(cps, false).contains("LOG"), "{name}: no log without the option");
        let lines: Vec<&str> = prog.lines().collect();
        let opens: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| **l == format!("(LOGOPEN,{LOG})")).map(|(i, _)| i).collect();
        // One before each of the four tolerance stops and one at the end.
        assert_eq!(opens.len(), 5, "{name}:\n{prog}");
        for &o in &opens {
            let close = o + lines[o..].iter().position(|l| *l == "(LOGCLOSE)").expect("LOGCLOSE");
            let logged: Vec<&str> = lines[o + 1..close].iter().map(|l| l.strip_prefix("(LOG,").expect("a LOG line")).collect();
            let shown: Vec<&str> = lines[o - logged.len()..o].iter().map(|l| l.strip_prefix("(DEBUG, ").expect("a DEBUG line")).collect();
            assert_eq!(logged, shown, "{name}: the file gets the lines on the screen");
            let test = lines[..o].iter().rposition(|l| l.contains(" if [")).expect("a test");
            assert!(lines[test].contains("#<_task> EQ 1"), "{name}: {:?} guards the log", lines[test]);
        }
    }
}

/// A log file name that is not a plain file name is refused by name.
#[test]
fn a_log_file_name_with_a_path_or_delimiter_is_refused() {
    for cps in [TORMACH, LINUXCNC] {
        for bad in ["../x.txt", "a b", "x)", "/tmp/x"] {
            let opts = json!({ "retractMode": "g28", "probeLogFile": bad });
            let out = engine::run_with(cps, &Value::Null, &three_probes(), &opts).expect("post");
            assert!(out.warnings.iter().any(|w| w.contains("probe log file name")), "{bad}: {:?}", out.warnings);
            assert!(!out.program.contains("LOGOPEN"), "{bad}: no file is opened");
        }
    }
}
