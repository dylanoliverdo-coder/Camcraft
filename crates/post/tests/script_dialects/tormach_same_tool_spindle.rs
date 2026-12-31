//! Provenance: #6139, original tests of our stream and the Tormach post's same-tool run-on.
//! Gate map: covers assets/posts/tormach.cps, camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};

const POST: &str = include_str!("../../../../assets/posts/tormach.cps");
const MACHINE: &str = include_str!("../../../../assets/machines/tormach-770mx.mch");

/// One drill section with tool `tool` at `rpm`; `extra` holds the
/// section's own PARAM lines (direction, coolant, stops, setup).
fn section(tool: u32, rpm: u32, extra: &str) -> String {
    format!(
        "{extra}PARAM SpindleSpeed {rpm}\nTOOL {tool} DRILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nPlunge 20000 10000 -10000 F120000\nRapid 20000 10000 2000\nENDSECTION\n"
    )
}

fn post(stream: &str) -> String {
    let mch = parse_mch(MACHINE).expect("machine");
    let out = engine::run(POST, &machine::mirror(&mch), stream).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn count(program: &str, line: &str) -> usize {
    program.lines().filter(|l| *l == line).count()
}

/// The lines between the end of the first section's cut and the first
/// traverse of the second section.
fn boundary(program: &str) -> Vec<&str> {
    let lines: Vec<_> = program.lines().collect();
    let cuts: Vec<_> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| l.starts_with("G1 ").then_some(i))
        .collect();
    let first_cut = *cuts.first().expect("first cut");
    let second_traverse = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == "G0 X20 Y10")
        .map(|(i, _)| i)
        .nth(1)
        .expect("second section traverse");
    lines[first_cut + 1..second_traverse].to_vec()
}

/// #6139: the same tool, speed and direction run on: no M5, no M9, no
/// new S M3 or M8, and no G53 G0 Z0 between the two sections. The
/// second section's first traverse goes to its clearance height first.
#[test]
fn same_tool_speed_and_direction_keep_the_spindle_coolant_and_height() {
    let program = post(&(section(4, 9500, "") + &section(4, 9500, "")));
    let between = boundary(&program);
    for word in ["M5", "M9", "M8", "S9500 M3", "G53 G0 Z0", "G30", "T4 M6"] {
        assert!(!between.contains(&word), "{word} between the sections:\n{program}");
    }
    assert_eq!(count(&program, "S9500 M3"), 1, "{program}");
    assert_eq!(count(&program, "M8"), 1, "{program}");
    assert_eq!(count(&program, "M9"), 1, "{program}");
    assert_eq!(count(&program, "M5"), 1, "{program}");
    assert_eq!(
        count(&program, "(SPINDLE 9500 RPM NEEDS THE HIGH BELT RANGE)"),
        1,
        "{program}"
    );
    // #1614: the length offset is restated, then Z goes to the
    // clearance before X Y.
    let at = between.iter().position(|l| *l == "G43 H4").expect("G43 H4");
    assert_eq!(between.get(at + 1), Some(&"G0 Z25.4"), "{program}");
    assert_eq!(between.last(), Some(&"G0 Z25.4"), "{program}");
    // The end of the program still stops everything before the lift.
    assert!(program.ends_with("M9\nM5\nG53 G0 Z0\nM30\n"), "{program}");
}

/// #6139: a change of speed, of direction or of tool stops the spindle
/// and goes to the top of Z travel, as before.
#[test]
fn a_new_speed_direction_or_tool_still_stops_and_lifts() {
    let cases = [
        section(4, 9500, "") + &section(4, 9000, ""),
        section(4, 9500, "") + &section(4, 9500, "PARAM MillSpindle reverse\n"),
        section(4, 9500, "") + &section(7, 9500, ""),
    ];
    for stream in &cases {
        let program = post(stream);
        let between = boundary(&program);
        let stop = between.iter().position(|l| *l == "M5").expect("M5");
        assert_eq!(between.get(stop - 1), Some(&"M9"), "{program}");
        assert!(between[stop..].contains(&"G53 G0 Z0"), "{program}");
        assert_eq!(count(&program, "M5"), 2, "{program}");
        let starts = program
            .lines()
            .filter(|l| l.starts_with('S') && (l.ends_with(" M3") || l.ends_with(" M4")))
            .count();
        assert_eq!(starts, 2, "{program}");
    }
}

/// #6139: an M0 or M1 after the first section stops the spindle and the
/// coolant before the stop, and the tool reloads after it.
#[test]
fn a_stop_between_the_sections_still_stops_the_spindle_first() {
    for (ask, word) in [("stop", "M0"), ("optional-stop", "M1")] {
        let first = section(4, 9500, &format!("PARAM AfterOperation {ask}\n"));
        let program = post(&(first + &section(4, 9500, "")));
        let between = boundary(&program);
        let at = between.iter().position(|l| *l == word).expect("stop");
        assert_eq!(&between[at - 2..at], ["M9", "M5"], "{program}");
        assert!(between[at..].contains(&"T4 M6"), "{program}");
        assert!(between[at..].contains(&"S9500 M3"), "{program}");
    }
}

/// #6139: a new setup or a new work offset is a stop between the
/// sections, even with the same tool and speed.
#[test]
fn a_new_setup_or_work_offset_still_stops_and_lifts() {
    let cases = [
        section(4, 9500, "PARAM SetupName Top\n") + &section(4, 9500, "PARAM SetupName Side\n"),
        section(4, 9500, "") + &section(4, 9500, "PARAM WorkOffset 2\n"),
    ];
    for stream in &cases {
        let program = post(stream);
        let between = boundary(&program);
        assert!(between.contains(&"M5"), "{program}");
        assert!(between.contains(&"G53 G0 Z0"), "{program}");
        assert_eq!(count(&program, "S9500 M3"), 2, "{program}");
    }
}

/// #6139: a kept spindle with a new coolant ask stops the old coolant
/// and starts the new one; the spindle keeps running.
#[test]
fn a_new_coolant_ask_swaps_the_coolant_but_keeps_the_spindle() {
    let program =
        post(&(section(4, 9500, "") + &section(4, 9500, "PARAM Coolant mist\n")));
    let between = boundary(&program);
    assert!(!between.contains(&"M5"), "{program}");
    assert!(!between.contains(&"G53 G0 Z0"), "{program}");
    let off = between.iter().position(|l| *l == "M9").expect("M9");
    assert_eq!(between.get(off + 1), Some(&"M7"), "{program}");
    assert_eq!(count(&program, "S9500 M3"), 1, "{program}");
    assert!(program.ends_with("M9\nM5\nG53 G0 Z0\nM30\n"), "{program}");
}

/// #6139: an Off ask in both sections writes no coolant word, and the
/// spindle still runs on.
#[test]
fn coolant_off_in_both_sections_runs_on_with_no_coolant_word() {
    let off = "PARAM Coolant off\n";
    let program = post(&(section(4, 9500, off) + &section(4, 9500, off)));
    assert!(!program.lines().any(|l| matches!(l, "M7" | "M8" | "M9")), "{program}");
    assert_eq!(count(&program, "M5"), 1, "{program}");
}
