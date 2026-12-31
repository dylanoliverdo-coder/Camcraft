//! #4531 (items 1, 3 and 4): the Mazak canned cycles. A hole whose feed
//! or dwell differs from the open group's states its own words; a cycle
//! read after a G01/G02/G03 states G00 first, so the moves between holes
//! are rapids; a G73 or G83 always writes a positive Q, or is refused.
//! Provenance: MAZATROL MATRIX EIA/ISO programming manual for machining
//! centres: hole machining data is modal (pdf p201-p203, p217); X/Y
//! positioning of a cycle follows the group 01 mode (pdf p204); Q is
//! mandatory on G73 and G83, and Q0 gives alarm 809 (pdf p207, p215), as
//! the audit of #4531 reads it. Our own synthetic streams.
//! Gate map: covers assets/posts/mazak.cps (onCycle, cycleSeat, block),
//! camcraft_post::post::engine.

use camcraft_post::post::engine;
use serde_json::Value;

const MAZAK: &str = include_str!("../../../../assets/posts/mazak.cps");

const HEAD: &str = "; HSMW-CNC v1
PARAM OperationName Drill1
PARAM SpindleSpeed 1500.000000
PARAM ClearancePlane 10.000000
PARAM RetractPlane 3.000000
TOOL 3 DRILL-6
SECTION
Rapid X 10000 Y 10000 Z 10000
Rapid X 10000 Y 10000 Z 1000
";

fn post(body: &str) -> engine::PostOutput {
    let stream = format!("{HEAD}{body}ENDSECTION\n");
    engine::run_with(MAZAK, &Value::Null, &stream, &Value::Null).expect("post engine")
}

fn words(line: &str) -> Vec<&str> {
    line.split('(').next().unwrap_or("").split_whitespace().collect()
}

/// The blocks from the first line that holds `g` on.
fn from_cycle<'a>(program: &'a str, g: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = program.lines().collect();
    let at = lines.iter().position(|l| words(l).contains(&g)).unwrap_or_else(|| panic!("no {g} block:\n{program}"));
    lines[at..].to_vec()
}

#[test]
fn mazak_hole_with_a_changed_feed_states_its_feed() {
    // Two holes at one XY, no move between them: the open group's
    // shortcut would post the second as a bare X Y at the old feed.
    let out = post(
        "CYCLE DRILL X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 0 P 0 F 60000 AT 1
CYCLE DRILL X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 0 P 0 F 120000 AT 1
",
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let after = from_cycle(&out.program, "G81");
    assert!(
        after.iter().any(|l| words(l).contains(&"F120.")),
        "the second hole's F120 is written, not left to the modal F60:\n{}",
        out.program
    );
}

#[test]
fn mazak_hole_with_a_changed_dwell_states_its_dwell() {
    // REAM is G85; a dwell on it is written as P, which is modal.
    let out = post(
        "CYCLE REAM X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 0 P 500 F 60000 AT 1
CYCLE REAM X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 0 P 1000 F 60000 AT 1
",
    );
    let after = from_cycle(&out.program, "G85");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(after.iter().any(|l| words(l).contains(&"P500")), "the first hole's dwell:\n{}", out.program);
    assert!(
        after.iter().any(|l| words(l).contains(&"P1000")),
        "the second hole's dwell is written, not left to the modal P500:\n{}",
        out.program
    );
}

#[test]
fn mazak_cycle_after_a_feed_move_states_g00() {
    // The last move is a G01 that ends on the hole at its R plane.
    let out = post(
        "Feed X 0 Y 10000 Z 1000 F 60000
Feed X 10000 Y 10000 Z 1000 F 60000
CYCLE DRILL X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 0 P 0 F 60000 AT 4
",
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    let cycle = lines.iter().position(|l| words(l).contains(&"G81")).expect("the cycle is written");
    let feed = lines[..cycle].iter().rposition(|l| words(l).contains(&"G01")).expect("the feed is written");
    assert!(
        lines[feed + 1..=cycle].iter().any(|l| words(l).contains(&"G00")),
        "G00 is stated between the G01 and the cycle, so the cycle positions at rapid:\n{}",
        out.program
    );
}

/// #4531: the same after an arc. The last move is a G03 that ends on the
/// hole at its R plane, so no seat move comes between.
#[test]
fn mazak_cycle_after_an_arc_states_g00() {
    let out = post(
        "Feed X 0 Y 10000 Z 1000 F 60000
Arc CCW X 10000 Y 10000 Z 1000 F 60000 I 5000 J 10000
CYCLE DRILL X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 0 P 0 F 60000 AT 4
",
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    let cycle = lines.iter().position(|l| words(l).contains(&"G81")).expect("the cycle is written");
    let arc = lines[..cycle].iter().rposition(|l| words(l).contains(&"G03")).expect("the arc is written");
    assert!(
        lines[arc + 1..=cycle].iter().any(|l| words(l).contains(&"G00")),
        "G00 is stated between the G03 and the cycle, so the cycle positions at rapid:\n{}",
        out.program
    );
}

#[test]
fn mazak_peck_cycle_without_q_is_refused() {
    for (kind, g) in [("PECK", "G73"), ("DEEP", "G83")] {
        let out = post(&format!("CYCLE {kind} X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 0 P 0 F 60000 AT 1\n"));
        assert!(
            out.warnings.iter().any(|w| w.contains(g) && w.contains('Q')),
            "{g} with no positive Q is refused by name (Q is mandatory; Q0 is alarm 809): {:?}\n{}",
            out.warnings,
            out.program
        );
        assert!(
            !out.program.lines().any(|l| words(l).contains(&g)),
            "a refused {g} is not written:\n{}",
            out.program
        );
    }
}

#[test]
fn mazak_peck_cycle_with_q_still_posts() {
    let out = post("CYCLE PECK X 10000 Y 10000 Z -12000 R 1000 ENTRY 0 Q 4000 P 0 F 60000 AT 1\n");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.lines().any(|l| words(l).contains(&"G73") && words(l).contains(&"Q4.")),
        "{}",
        out.program
    );
}
