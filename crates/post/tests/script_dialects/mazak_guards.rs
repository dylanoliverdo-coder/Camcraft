//! #4344 (N limit) and #4531 (items 2 and 6): the Mazak block numbers
//! stay within five digits, every section that cancels the length offset
//! (G49) states it again (G43 H) before it moves (a program with no tool
//! called is refused by name), and comment text holds only characters of
//! the ISO tape code table.
//! Provenance: MAZATROL MATRIX EIA/ISO programming manual for machining
//! centres: five digits after N; G49 cancels the tool length offset and
//! G43 H applies it (pdf p127-p128, p307); the ISO code table has upper
//! case letters only, and other characters are an input error (pdf p23,
//! p26-p27), as the audits of #4130 and #4531 read it. Our own synthetic
//! streams.
//! Gate map: covers assets/posts/mazak.cps (nextSeq, block, startPreamble,
//! clean), camcraft_post::post::engine, camcraft_post::post::options.

use camcraft_post::post::{
    engine,
    options::{declared_options, OptionKind},
};
use serde_json::{json, Value};
use std::fmt::Write as _;

const MAZAK: &str = include_str!("../../../../assets/posts/mazak.cps");

/// The words of a block, its comment dropped.
fn words(line: &str) -> Vec<&str> {
    line.split('(').next().unwrap_or("").split_whitespace().collect()
}

/// One milling section of `feeds` short feed moves.
fn long_stream(feeds: usize) -> String {
    let mut s = String::from(
        "; HSMW-CNC v1
PARAM SpindleSpeed 3000.000000
PARAM ClearancePlane 20.000000
PARAM RetractPlane 5.000000
TOOL 1 MILL-6
SECTION
Rapid X 0 Y 0 Z 20000
Rapid X 0 Y 0 Z 5000
",
    );
    for i in 0..feeds {
        let _ = writeln!(s, "Feed X {} Y {} Z -1000 F 300000", (i % 2) * 10000, (i % 3) * 1000);
    }
    s.push_str("Rapid X 0 Y 0 Z 20000\nENDSECTION\n");
    s
}

#[test]
fn mazak_first_sequence_number_option_stops_at_99999() {
    let options = declared_options(MAZAK).expect("Mazak options parse");
    let start = options.iter().find(|o| o.key == "sequenceNumberStart").expect("the option is declared");
    match &start.kind {
        OptionKind::Integer { max, .. } => {
            assert_eq!(*max, Some(99999), "the N word has five digits: the option stops at 99999")
        }
        other => panic!("sequenceNumberStart is an integer option, not {other:?}"),
    }
}

#[test]
fn mazak_long_program_never_numbers_a_block_past_n99999() {
    // Every block, step 10: more than 9,999 blocks reach N100000.
    let options = json!({ "showSequenceNumbers": "every-block", "sequenceNumberIncrement": 10 });
    let out = engine::run_with(MAZAK, &Value::Null, &long_stream(10_050), &options).expect("post engine");
    let numbers: Vec<u64> = out
        .program
        .lines()
        .filter_map(|l| l.split_whitespace().next()?.strip_prefix('N')?.parse().ok())
        .collect();
    assert!(numbers.len() > 9_000, "the fixture is numbered: {} N words", numbers.len());
    let past: Vec<&u64> = numbers.iter().filter(|n| **n > 99_999).collect();
    assert!(past.is_empty(), "N words past N99999: {:?}", &past[..past.len().min(3)]);
    assert!(
        out.warnings.iter().any(|w| w.contains("N99999")),
        "a program longer than the five-digit block numbers is refused by name: {:?}",
        out.warnings
    );
}

#[test]
fn mazak_short_numbered_program_is_not_refused() {
    let options = json!({ "showSequenceNumbers": "every-block", "sequenceNumberStart": 99000 });
    let out = engine::run_with(MAZAK, &Value::Null, &long_stream(3), &options).expect("post engine");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    assert!(out.program.lines().any(|l| l.starts_with("N99000 ")), "{}", out.program);
}

/// Two sections, a TOOL record before the first only: the second section
/// runs on with the same tool.
const SECOND_SECTION_NO_TOOL: &str = "; HSMW-CNC v1
PARAM OperationName A
PARAM SpindleSpeed 3000.000000
PARAM ClearancePlane 20.000000
PARAM RetractPlane 5.000000
TOOL 3 MILL-6
SECTION
Rapid X 0 Y 0 Z 20000
Feed X 0 Y 0 Z -1000 F 300000
Rapid X 0 Y 0 Z 20000
ENDSECTION
PARAM OperationName B
PARAM SpindleSpeed 3000.000000
SECTION
Rapid X 10000 Y 0 Z 20000
Feed X 10000 Y 0 Z -1000 F 300000
Rapid X 10000 Y 0 Z 20000
ENDSECTION
";

#[test]
fn mazak_each_g49_is_followed_by_g43_before_motion() {
    let out = engine::run_with(MAZAK, &Value::Null, SECOND_SECTION_NO_TOOL, &Value::Null).expect("post engine");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let mut cancelled = false;
    let mut g49s = 0;
    for line in out.program.lines() {
        let ws = words(line);
        if ws.contains(&"G49") {
            cancelled = true;
            g49s += 1;
        }
        if ws.contains(&"G43") {
            assert!(ws.contains(&"H3"), "the length offset of the tool in the spindle: `{line}`");
            cancelled = false;
        }
        let moves = ws.iter().any(|w| ["G00", "G01", "G02", "G03"].contains(w))
            && ws.iter().any(|w| w.starts_with('X') || w.starts_with('Y') || w.starts_with('Z'));
        let home = ws.contains(&"G28") || ws.contains(&"G53");
        assert!(!(moves && !home && cancelled), "`{line}` moves with the length offset cancelled:\n{}", out.program);
    }
    assert_eq!(g49s, 2, "each section's preamble cancels:\n{}", out.program);
}

/// User text with lower case letters and the characters the ISO tape
/// code table does not hold.
const LOWER_CASE_TEXT: &str = "; HSMW-CNC v1
PARAM SetupName setup_one
PARAM OperationName rough {pass}|a~b!c\\d
PARAM ToolKind flat end mill
PARAM SpindleSpeed 3000.000000
PARAM ClearancePlane 20.000000
PARAM RetractPlane 5.000000
TOOL 2 Flat_mill
SECTION
Rapid X 0 Y 0 Z 20000
Feed X 0 Y 0 Z -1000 F 300000
Rapid X 0 Y 0 Z 20000
ENDSECTION
";

#[test]
fn mazak_comment_text_holds_iso_tape_characters_only() {
    let options = json!({ "writeToolList": true, "writeMachine": true });
    let machine = json!({ "name": "vmc_one {lab}" });
    let out = engine::run_with(MAZAK, &machine, LOWER_CASE_TEXT, &options).expect("post engine");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let mut comments = 0;
    for line in out.program.lines() {
        let Some((_, rest)) = line.split_once('(') else { continue };
        comments += 1;
        assert!(
            !rest.chars().any(|c| c.is_ascii_lowercase() || "!_\\{}|~".contains(c)),
            "`{line}`: a character outside the ISO tape code table:\n{}",
            out.program
        );
    }
    assert!(comments >= 4, "the fixture writes its comments:\n{}", out.program);
    assert!(out.program.contains("ROUGH"), "the text is kept, in upper case:\n{}", out.program);
}

/// A section with no TOOL record anywhere before it: no tool is in the
/// spindle, so there is no length offset to state after the G49.
const SECTION_WITHOUT_ANY_TOOL: &str = "; HSMW-CNC v1
PARAM OperationName A
PARAM SpindleSpeed 3000.000000
PARAM ClearancePlane 20.000000
PARAM RetractPlane 5.000000
SECTION
Rapid X 0 Y 0 Z 20000
Feed X 0 Y 0 Z -1000 F 300000
Rapid X 0 Y 0 Z 20000
ENDSECTION
";

#[test]
fn mazak_section_without_any_tool_is_refused() {
    let out = engine::run_with(MAZAK, &Value::Null, SECTION_WITHOUT_ANY_TOOL, &Value::Null).expect("post engine");
    assert!(
        out.warnings.iter().any(|w| w.contains("G43") && w.contains("no tool")),
        "a section that cuts after G49 with no tool called has no offset to state: refused by name: {:?}\n{}",
        out.warnings,
        out.program
    );
}
