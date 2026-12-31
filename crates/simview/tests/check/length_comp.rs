//! #9518: the tool length compensation. A called tool that goes to a Z of the program with the
//! compensation off, or with the H of another number, is named by NC line, and the run does not
//! exit 0. A machine that sets the length itself is stated, or it is the default of its dialect.
//!
//! Gate map: covers camcraft-simview src/check/length.rs, src/check/program.rs and
//! src/check/args.rs.
//!
//! Provenance: the slot program of this suite with the three changes of the issue, and our own
//! programs.

use std::collections::BTreeMap;

use camcraft_gcode::{Dialect, IndexedA};
use camcraft_simview::check::inputs::DIALECTS;
use camcraft_simview::check::length::{self, LengthComp};
use camcraft_simview::check::program as nc;
use camcraft_simview::check::report::{Finding, Report};

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The finding of a tool with the compensation off.
fn off(lines: &str, tool: u32) -> String {
    format!(
        "NOT JUDGED  tool length: {lines}: T{tool} goes to a Z of the program with the tool length compensation off (no G43 H{tool} is active): \
         the control does not add the length of the tool there, and the run reads the Z as the place of the tip \
         (--length-comp machine states a machine that sets the length with no G43 H)"
    )
}

/// The finding of a tool with the H of another number.
fn other(lines: &str, tool: u32, h: u32) -> String {
    format!(
        "NOT JUDGED  tool length: {lines}: T{tool} goes to a Z of the program with G43 H{h} active: \
         the run does not know the length that the register H{h} holds, and it reads the Z as the place of the tip of T{tool}"
    )
}

/// The note of a machine that sets the length, with the first line that it reads so.
fn note(source: &str, line: usize) -> String {
    format!("note        tool length: the machine sets the length of each tool ({source}): a Z with no G43 H active is read as the place of the tip, from line {line} on")
}

/// What `length::check` says of `body`, which starts on line 3, with an A axis.
fn named_with(body: &str, stated: Option<LengthComp>, dialect: &str) -> Vec<String> {
    let text = format!("G21\nG90 G17 G94 G54 G40 G49 G80\n{body}M30\n");
    let wcs = BTreeMap::from([(1, [0.0, 0.0, -500.0]), (2, [0.0, 0.0, -500.0])]);
    let read = nc::read_with(&text, Dialect::fanuc(), &wcs, None, &[], Some(IndexedA { reversed: false }), None).expect("the program parses");
    let mut report = Report::default();
    length::check(&read, stated, dialect, &mut report);
    report.findings().iter().map(Finding::text).collect()
}

/// [`named_with`] for a FANUC program with no `--length-comp`.
fn named(body: &str) -> Vec<String> {
    named_with(body, None, "fanuc")
}

/// The run of `check_exits_0_when_each_check_ran_and_passed` on `body`, with `flags`.
fn run(name: &str, body: &str, flags: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(&format!("length-{name}.nc"), body);
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let mut args = vec![nc.as_str(), "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100", "--no-fixture"];
    args.extend_from_slice(flags);
    let o = check(&args);
    (o.status.code(), text(&o))
}

/// The slot program with no `G43 H1` block: its moves are on lines 7 to 11.
fn no_g43() -> String {
    program("").replace("G43 H1\n", "")
}

#[test]
fn the_three_programs_of_the_issue_are_named_by_line_and_do_not_exit_0() {
    let slot = program("");
    // The slot program as it is: each check passes, and nothing names the tool length.
    let (code, out) = run("slot", &slot, &[]);
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("tool length"), "{out}");
    let cases = [
        // Line 10 goes along X only, at the Z of line 9.
        ("none", no_g43(), off("lines 7-11", 1)),
        ("other", slot.replace("G43 H1", "G43 H3"), other("lines 8-12", 1, 3)),
        // The block comes after the cut, on line 11: the retract on line 12 has it.
        ("late", no_g43().replace("G1 X30. F600.\n", "G1 X30. F600.\nG43 H1\n"), off("lines 7-9", 1)),
    ];
    for (name, body, finding) in cases {
        assert_ne!(body, slot, "{name}");
        let (code, out) = run(name, &body, &[]);
        assert_eq!(code, Some(3), "{name}:\n{out}");
        assert!(out.contains(&finding), "{name}:\n{out}");
        assert_eq!(out.lines().filter(|l| l.starts_with("NOT JUDGED")).count(), 1, "{name}: no other check changes:\n{out}");
        assert!(!out.contains("FAIL") && out.contains("result: NOT JUDGED"), "{name}:\n{out}");
    }
}

#[test]
fn a_move_along_x_and_y_before_the_g43_block_is_not_named() {
    // The layout of many posts: the tool goes over the place first, and `G43 H1` comes with the first Z.
    // The Z of a comment is no Z word.
    assert_eq!(named("T1 M6\nS8000 M3\nG0 X-30. Y0. (THEN Z10.)\nG43 H1 Z10.\nG1 Z-2. F300.\nG0 Z10.\n"), [] as [&str; 0]);
    // With no `G43` the lines that state a Z are named, and the move along X and Y is not.
    assert_eq!(named("T1 M6\nS8000 M3\nG0 X-30. Y0.\nG0 Z10.\nG1 Z-2. F300.\nG1 X30.\nG0 Z10.\n"), [off("lines 6-9", 1)]);
    // A Z word that states the Z of the line before moves no axis in the reader. It is named.
    assert_eq!(named("T1 M6\nG43 H1\nG0 X0. Y0. Z10.\nG49\nG0 X5. Z10.\n"), [off("line 7", 1)]);
    // A computed Z word is a Z word: a parameter and an expression.
    assert_eq!(named("#500=10\nT1 M6\nG43 H1\nG0 X0. Y0. Z10.\nG49\nG0 X5. Z#500\n"), [off("line 8", 1)]);
    assert_eq!(named("#500=10\nT1 M6\nG43 H1\nG0 X0. Y0. Z10.\nG49\nG0 X5. Z[#500]\n"), [off("line 8", 1)]);
    // The second hole of a canned cycle has no Z word on its line (6), and the Z slide moves.
    assert_eq!(named("T1 M6\nG0 X0. Y0. Z10.\nG99 G81 Z-5. R2. F100.\nX10.\nG80\n"), [off("lines 4-6", 1)]);
}

#[test]
fn an_arc_in_a_vertical_plane_moves_the_z_slide_with_no_z_word() {
    // The tool is at X0 Y0 Z10. The two ends of each arc have one Z and its block has no Z
    // word, and the Z slide moves between them. `comp` is `G49` on a line of its own, or nothing.
    let arc = |comp: &str, block: &str| named(&format!("T1 M6\nG43 H1\nG0 X0. Y0. Z10.\n{comp}{block}\nG17\n"));
    for block in [
        // A half circle in each plane and in each direction.
        "G18 G2 X10. I5. K0. F100.",
        "G18 G3 X10. I5. K0. F100.",
        "G19 G2 Y10. J5. K0. F100.",
        "G19 G3 Y10. J5. K0. F100.",
        // A full circle from its side, from its top and from its bottom.
        "G18 G2 I5. K0. F100.",
        "G19 G2 J5. K0. F100.",
        "G18 G2 I0. K-5. F100.",
        "G19 G3 J0. K5. F100.",
        // An arc with an R word, and a chord the short way and the long way.
        "G18 G2 X10. R5. F100.",
        "G19 G3 Y10. R5. F100.",
        "G18 G2 X6. I3. K-4. F100.",
        "G18 G3 X6. I3. K-4. F100.",
    ] {
        assert_eq!(arc("G49\n", block), [off("line 7", 1)], "{block}");
        // With the H of the tool active the arc is not named.
        assert_eq!(arc("", block), [] as [&str; 0], "{block}");
    }
    // An arc in the XY plane with no Z word does not move the Z slide.
    assert_eq!(arc("G49\n", "G17 G2 X10. I5. J0. F100."), [] as [&str; 0]);
}

#[test]
fn g49_and_h0_turn_the_compensation_off() {
    // Lines 5 and 6 have H1. `G49` on line 7 ends it for lines 8 and 9.
    assert_eq!(named("T1 M6\nG43 H1\nG0 X0. Y0. Z10.\nG1 Z-2. F300.\nG49\nG0 Z10.\nG0 Z30.\n"), [off("lines 8-9", 1)]);
    // H0 is the register with no length.
    assert_eq!(named("T1 M6\nG43 H0\nG0 X0. Y0. Z10.\n"), [off("line 5", 1)]);
    // No tool is called: the checks that need a tool name these lines.
    assert_eq!(named("G0 X0. Y0. Z10.\nG43 H3\nG0 Z20.\n"), [] as [&str; 0]);
}

#[test]
fn a_z_that_a_reference_move_states_needs_no_compensation() {
    // G53 and G28 state the gauge line. A move along X and Y there, and an increment from there, stay on it.
    assert_eq!(named("T1 M6\nG53 G0 Z0.\nG0 X5. Y5.\nG91 G0 Z-20.\nG90\n"), [] as [&str; 0]);
    assert_eq!(named("T1 M6\nG91 G28 Z0.\nG90\nG0 X5. Y5.\n"), [] as [&str; 0]);
    // The intermediate point of a G28 is a place of the tip, and so is the next Z word.
    assert_eq!(named("T1 M6\nG53 G0 Z0.\nG28 Z50.\nG0 Z10.\n"), [off("lines 5-6", 1)]);
}

#[test]
fn the_tool_change_layouts_of_the_posts_are_not_named() {
    // The cut of one tool. It ends at Z10.
    let cut = "G0 X0. Y0.\nG0 Z5.\nG1 Z-2. F300.\nG0 Z10.\n";
    // `G43 H<n>` on a block of its own, and on the block of the first Z.
    let alone = format!("T1 M6\nG43 H1\nG0 Z50.\n{cut}G91 G28 Z0.\nG90\nT2 M6\nG43 H2\nG0 Z50.\n{cut}");
    let with_z = format!("T1 M6\nG0 G43 H1 Z50.\n{cut}G91 G28 Z0.\nG90\nT2 M6\nG0 G43 H2 Z50.\n{cut}");
    // The tool goes up to a Z of the program before the tool change: the H of the tool is active there.
    let lift = format!("G0 Z50.\nT1 M6\nG43 H1\n{cut}G0 Z50.\nT2 M6\nG43 H2\n{cut}");
    // `G49` before each tool change: the Z slide goes up at the gauge line only.
    let safe = format!("G49\nG53 G0 Z0.\nT1 M6\nG43 H1\nG53 G0 Z0.\n{cut}G49\nG53 G0 Z0.\nT2 M6\nG43 H2\nG53 G0 Z0.\n{cut}");
    for body in [alone, with_z, lift, safe] {
        assert_eq!(named(&body), [] as [&str; 0], "{body}");
    }
}

#[test]
fn the_h_of_the_tool_before_is_not_the_h_of_the_next_tool() {
    // T2 keeps H1 from line 6 to line 8. The move along X and Y on line 7 states no Z.
    let body = "T1 M6\nG43 H1\nG0 X0. Y0. Z10.\nT2 M6\nG0 X5. Y5.\nG0 Z8.\nG43 H2\nG0 Z10.\n";
    assert_eq!(named(body), [other("line 8", 2, 1)]);
}

#[test]
fn the_sections_of_one_tool_and_one_compensation_are_one_run() {
    // A spindle word and a work offset start a new section, and no new run.
    assert_eq!(named("T1 M6\nS1000 M3\nG0 X0. Y0. Z10.\nM5\nG0 Z20.\nG55\nS1000 M3\nG0 Z30.\n"), [off("lines 5-10", 1)]);
    // A new compensation and a new tool start one each.
    let body = "T1 M6\nG0 X0. Y0. Z10.\nG43 H1\nG0 Z20.\nG49\nG0 Z30.\nT2 M6\nG0 Z40.\nG43 H5\nG0 Z50.\n";
    assert_eq!(named(body), [off("line 4", 1), off("line 8", 1), off("line 10", 2), other("line 12", 2, 5)]);
}

#[test]
fn more_than_eight_runs_are_counted_in_one_finding() {
    // Tool t is called on line 2t + 1 and moves on line 2t + 2.
    let tools = |n: u32| (1..=n).map(|t| format!("T{t} M6\nG0 X0. Y0. Z{}.\n", 10 + t)).collect::<String>();
    let eight = named(&tools(8));
    assert_eq!(eight.len(), 8, "{eight:?}");
    assert_eq!((eight[0].as_str(), eight[7].as_str()), (off("line 4", 1).as_str(), off("line 18", 8).as_str()));
    let nine = named(&tools(9));
    assert_eq!(nine[..8], eight[..]);
    assert_eq!(nine[8..], ["NOT JUDGED  tool length: line 20: 1 more run of lines of this kind (the compensation off, or the H of another number)"]);
    let eleven = named(&tools(11));
    assert_eq!(eleven[8..], ["NOT JUDGED  tool length: lines 20-24: 3 more runs of lines of this kind (the compensation off, or the H of another number)"]);
}

#[test]
fn at_an_a_index_the_z_of_the_slide_decides() {
    // At A90 a move along Y is a move along Z in the part frame, and the slide stays (lines 8, 9).
    let body = "T1 M6\nG43 H1\nG0 X0. Y0. Z50.\nG49\nG0 A90.\nG0 Y10.\nG0 Y20.\nG0 Z60.\n";
    assert_eq!(named(body), [off("line 10", 1)]);
}

#[test]
fn a_machine_that_sets_the_length_reads_a_z_with_no_g43_as_the_tip() {
    let body = "T1 M6\nG0 X0. Y0. Z10.\nT2 M6\nG0 Z20.\n";
    let both = [off("line 4", 1), off("line 6", 2)];
    assert_eq!(named_with(body, Some(LengthComp::Machine), "fanuc"), [note("--length-comp machine", 4)]);
    let (machine, table) = (["grblhal", "tinyg", "carvera"], ["rs274", "linuxcnc", "fanuc", "haas", "tormach"]);
    for dialect in machine {
        let default = format!("the default of the {dialect} dialect; --length-comp program states a tool table");
        assert_eq!(named_with(body, None, dialect), [note(&default, 4)], "{dialect}");
        // The flag states a tool table on such a control.
        assert_eq!(named_with(body, Some(LengthComp::Program), dialect), both, "{dialect}");
    }
    for dialect in table {
        assert_eq!(named_with(body, None, dialect), both, "{dialect}");
    }
    // Each dialect name of the command line has a reading here.
    let mut all: Vec<&str> = machine.iter().chain(&table).copied().collect();
    let mut known = DIALECTS.to_vec();
    all.sort_unstable();
    known.sort_unstable();
    assert_eq!(all, known);
    // On such a machine the H of another number is not the length of the tool either, and the
    // note is for the first tool with no G43 (T2, line 7).
    let mixed = "T1 M6\nG43 H3\nG0 X0. Y0. Z10.\nT2 M6\nG49 G0 Z20.\n";
    assert_eq!(named_with(mixed, Some(LengthComp::Machine), "fanuc"), [note("--length-comp machine", 7), other("line 5", 1, 3)]);
    // A program with nothing to name has no note.
    assert_eq!(named_with("T1 M6\nG43 H1\nG0 X0. Y0. Z10.\n", Some(LengthComp::Machine), "fanuc"), [] as [&str; 0]);
}

#[test]
fn the_flag_gives_exit_0_to_a_program_with_no_g43_and_a_bad_value_is_refused() {
    let (code, out) = run("machine", &no_g43(), &["--length-comp", "machine"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains(&note("--length-comp machine", 7)) && out.contains("result: ok (each check ran and passed)"), "{out}");
    let (code, out) = run("program", &no_g43(), &["--length-comp", "program"]);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains(&off("lines 7-11", 1)), "{out}");
    for flags in [&["--length-comp", "table"][..], &["--length-comp", "machine", "--length-comp", "program"], &["--length-comp"]] {
        let (code, out) = run("bad", &no_g43(), flags);
        assert_eq!(code, Some(1), "{flags:?}:\n{out}");
        assert!(out.starts_with("camcraft-sim: --length-comp ") && !out.contains("tool length"), "{flags:?}:\n{out}");
    }
    assert_eq!(LengthComp::from_name("table"), Err("--length-comp needs program or machine, not \"table\"".to_owned()));
}

#[test]
fn the_dialect_of_a_control_with_no_tool_table_is_read_as_such_a_machine() {
    let nc = tmp("length-dialect.nc", "G21\nG90 G17 G94 G54\nT1 M6\nS8000 M3\nG0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-2. F300.\nG1 X30. F600.\nG0 Z10.\nM5\nM30\n");
    let run = |dialect: &str| text(&check(&[&nc, "--dialect", dialect, "--stock", STOCK, "--tools", TOOLS, "--start", "-30,0,100"]));
    for dialect in ["grblhal", "tinyg", "carvera"] {
        let out = run(dialect);
        let default = format!("the default of the {dialect} dialect; --length-comp program states a tool table");
        assert!(out.contains(&note(&default, 5)) && !out.contains("NOT JUDGED  tool length"), "{dialect}:\n{out}");
    }
    let out = run("fanuc");
    assert!(out.contains(&off("lines 5-9", 1)) && !out.contains("note        tool length"), "{out}");
}

#[test]
fn check_help_names_the_length_comp_flag() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("[--length-comp program|machine]") && out.contains("--length-comp  how the machine gets the length of a tool"), "{out}");
    assert_eq!(out.matches("[--length-comp program|machine]").count(), 2, "with --tools and with --job:\n{out}");
}
