//! #6172 acceptance: a measure-only `linuxcnc.cps` probe program (no offset
//! to write) shows each axis's deviation in a `#<_task>`-guarded DEBUG line
//! before that axis's out-of-tolerance `M2`, and its closing MSG names no `#`
//! parameter (a MSG comment puts in no values). A child module of
//! `probe_g10_l20`: it uses that module's posting helpers and controller
//! model, and keeps each file under 400 lines.
//!
//! Provenance: LinuxCNC G-code reference (`#<_task>`, `DEBUG` and `MSG`
//! comments, `o-word if`); our own fixtures.
//!
//! Gate map (M4.4): covers `assets/posts/linuxcnc.cps`.

use super::*;

/// The measure-only probe programs of `linuxcnc.cps` (`set_wcs` none), with
/// the shape each one probes: a face at Z20 (one axis) and a bore of R10 at
/// (30, 30) (two axes). The recorded tolerance is 0.5 mm.
fn measure_only() -> [(&'static str, Shape, usize); 2] {
    [
        ("probe_t99_face_none.cnc", Shape::Solid(vec![([10.0, 5.0, 20.0], [0.0, 0.0, 1.0])]), 1),
        ("probe_t99_bore_none.cnc", Shape::Bore([30.0, 30.0, 20.0], 10.0), 2),
    ]
}

#[test]
fn linuxcnc_measure_only_probe_has_no_offset_write_or_offset_guard() {
    let opts = json!({ "retractMode": "g28" });
    for (input, _, axes) in measure_only() {
        let prog = post(LINUXCNC, &recorded::input(input), &opts);
        assert!(!prog.contains("G10"), "{input} writes no offset:\n{prog}");
        assert!(prog.contains("(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)\nM0\n"), "{input}:\n{prog}");
        // #6172: one #<_task> test for each axis's report and one in each
        // tolerance test; no guard of an offset write.
        let task_ifs = prog.matches("#<_task> EQ 1").count();
        let out_of_tol = prog.matches("OUT OF TOLERANCE)").count();
        assert_eq!((out_of_tol, task_ifs), (axes, 2 * axes), "{input}:\n{prog}");
    }
}

/// #6172 (text): in a measure-only program each axis's DEBUG line stands
/// alone in an `o<n> if [#<_task> EQ 1]` block, before the tolerance test
/// of that axis and its `M2`; the closing MSG names no `#` parameter, as a
/// MSG comment shows its text as written. Inch and mm alike.
#[test]
fn linuxcnc_measure_only_reports_each_axis_before_its_m2_inside_a_task_test() {
    for units in ["mm", "inch"] {
        let opts = with_units(&json!({ "retractMode": "g28" }), units);
        let unit = if units == "inch" { " IN)" } else { " MM)" };
        for (input, _, axes) in measure_only() {
            let prog = post(LINUXCNC, &recorded::input(input), &opts);
            let lines: Vec<&str> = prog.lines().collect();
            let debug: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("(DEBUG, PROBE ")).map(|(i, _)| i).collect();
            let tests: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.ends_with(" OUT OF TOLERANCE)")).map(|(i, _)| i).collect();
            assert_eq!((debug.len(), tests.len()), (axes, axes), "{units} {input}:\n{prog}");
            for (k, (&d, &t)) in debug.iter().zip(&tests).enumerate() {
                assert!(lines[d].ends_with(unit), "{units} {input}: unit word:\n{prog}");
                assert!(lines[d].contains(&format!(" ERROR #{} ", 190 + k)), "{units} {input}: axis {k} reads #19{k}:\n{prog}");
                let o = lines[d - 1].strip_suffix(" if [#<_task> EQ 1]").unwrap_or_else(|| panic!("{units} {input}: DEBUG at {d} has no task test:\n{prog}"));
                assert_eq!(lines[d + 1], format!("{o} endif"), "{units} {input}: the task test holds the DEBUG line only:\n{prog}");
                // The report comes after this axis's deviation is computed and
                // before its own tolerance test and M2.
                assert!(lines[d - 2].starts_with(&format!("#{}=[", 190 + k)), "{units} {input}:\n{prog}");
                assert_eq!(t, d + 3, "{units} {input}: the tolerance test follows the report:\n{prog}");
                assert_eq!(lines[t + 1], "M2", "{units} {input}:\n{prog}");
            }
            let msg: Vec<&&str> = lines.iter().filter(|l| l.starts_with("(MSG,")).collect();
            assert!(msg.iter().all(|l| !l.contains('#')), "{units} {input}: a MSG puts in no parameter:\n{prog}");
        }
    }
}

/// #6172 (run): the measure-only programs run in the LinuxCNC model. Out of
/// tolerance, the program ends on `M2` with the deviation already shown; in
/// tolerance, it shows each axis and stops on `M0`; in the UI preview
/// (`#<_task>` = 0) it shows nothing. The old order (DEBUG after the `M2`)
/// shows nothing out of tolerance, and an unguarded DEBUG shows in preview.
#[test]
fn linuxcnc_measure_only_shows_the_deviation_before_an_out_of_tolerance_stop() {
    let opts = json!({ "retractMode": "g28" });
    for (input, shape, axes) in measure_only() {
        // 1 mm off on the first probed axis: past the 0.5 mm tolerance.
        let out: Pt = if axes == 1 { [0.0, 0.0, -1.0] } else { [1.0, 0.0, 0.0] };
        let prog = post(LINUXCNC, &recorded::input(input), &opts);

        let bad = eval(&prog, &shape, base_config(true, [0.0; 3]), out);
        assert_eq!(bad.stop, Stop::M2, "{input}: out of tolerance ends the program:\n{prog}");
        assert_eq!(bad.debug_lines.len(), 1, "{input}: the first axis is shown before its M2: {:?}", bad.debug_lines);

        let good = eval(&prog, &shape, base_config(true, [0.0; 3]), SHIFT);
        assert!(matches!(good.stop, Stop::Halt(_)), "{input}: in tolerance stops on M0: {:?}", good.stop);
        assert_eq!(good.debug_lines.len(), axes, "{input}: each axis is shown: {:?}", good.debug_lines);

        let preview = eval(&prog, &shape, base_config(false, [0.0; 3]), out);
        assert!(preview.debug_lines.is_empty(), "{input}: no unprobed value in preview: {:?}", preview.debug_lines);

        // Negative controls: the report moved after the M2 test, and the
        // report with no task test.
        let unguarded = prog.replace("if [#<_task> EQ 1]", "if [1 EQ 1]");
        let leaked = eval(&unguarded, &shape, base_config(false, [0.0; 3]), out);
        assert_eq!(leaked.debug_lines.len(), axes, "{input}: an unguarded report shows in preview");
        let late = report_after_tolerance_test(&prog);
        assert_ne!(late, prog, "{input}: the control moved a line");
        let hidden = eval(&late, &shape, base_config(true, [0.0; 3]), out);
        assert_eq!((hidden.stop, hidden.debug_lines.len()), (Stop::M2, 0), "{input}: the old order hides the value");
    }
}

/// Moves each `o<n> if [#<_task> EQ 1]` / DEBUG / endif block to after the
/// tolerance test that follows it: the order before #6172.
fn report_after_tolerance_test(prog: &str) -> String {
    let mut lines: Vec<String> = prog.lines().map(str::to_owned).collect();
    let mut i = 0;
    while i + 7 <= lines.len() {
        if lines[i].ends_with(" if [#<_task> EQ 1]") && lines[i + 1].starts_with("(DEBUG,") && lines[i + 4].ends_with(" OUT OF TOLERANCE)") {
            let report: Vec<String> = lines.drain(i..i + 3).collect();
            lines.splice(i + 4..i + 4, report);
            i += 7;
        } else {
            i += 1;
        }
    }
    lines.join("\n") + "\n"
}
