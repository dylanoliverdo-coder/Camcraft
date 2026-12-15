//! Cutter radius compensation (#2223, review of #4733): while compensation holds moves (the moves after the engage are
//! laid down only when the next one is known), anything the parser records against the current section or the
//! current move count would be recorded too early. A frame change inside a held span - a `G10 L2` of the active
//! work offset, or an A index turn - is refused by line. A dwell, a stop and a passive M code are refused where they are recorded while
//! the span is held: on the engage block, inside the span and on a G40 block with no XY motion. Compensation at an A
//! index other than 0 is refused by line: its corner arcs are not turned into the part frame.
//! Provenance: G10 L2 and G40/G41/G42 from RS-274/NGC (NISTIR 6556 §3.5.5, §3.5.16) and the public FANUC milling
//! operator manual. The contours are invented round numbers.

use camcraft_gcode::ParseOptions;

use crate::cutter_comp::with_d;
use crate::parse_in_time;

/// A frame change inside a held span: the G10 on line 6 moves G54 while G41 holds the moves of lines 5 and 7.
const G10_ACTIVE: &str =
    "G21 G90 G17 G54\nG10 L2 P1 X0. Y0. Z0.\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nG10 L2 P1 X20.\nG1 X0.\nG1 Y10.\nG40 G1 X-5.\nM30";

fn refused_on(nc: &str, opts: &ParseOptions, line: usize, words: &[&str]) {
    let err = match parse_in_time(nc, opts) {
        Ok(p) => panic!("expected a refusal on line {line}, got {} sections", p.sections.len()),
        Err(e) => e,
    };
    assert_eq!(err.line(), line, "wrong line: {err}");
    let msg = err.to_string();
    for w in words {
        assert!(msg.contains(w), "'{msg}' does not name '{w}'");
    }
}

#[test]
fn a_frame_change_inside_a_held_span_is_refused_on_its_g10_line() {
    refused_on(G10_ACTIVE, &with_d(&[(1, 1.0)]), 6, &["G10 L2", "G54", "compensation", "G40"]);
}

#[test]
fn a_g10_of_another_offset_inside_a_held_span_is_read() {
    let nc = G10_ACTIVE.replace("G10 L2 P1 X20.", "G10 L2 P2 X20.");
    let p = parse_in_time(&nc, &with_d(&[(1, 1.0)])).unwrap_or_else(|e| panic!("G55 is not the frame of the span: {e}"));
    assert_eq!(p.sections.len(), 1, "no frame change: one section");
}

#[test]
fn the_same_g10_without_compensation_starts_a_new_section() {
    let nc = G10_ACTIVE.replace(" G41", "").replace(" D1", "").replace("G40 ", "");
    let p = parse_in_time(&nc, &ParseOptions::default()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.sections.len(), 2, "the G10 of the active offset starts a section");
}

fn passive(code: u16) -> ParseOptions {
    ParseOptions { passive_m: vec![code], ..with_d(&[(1, 1.0)]) }
}

#[test]
fn a_passive_m_code_inside_a_held_span_is_refused() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nG1 X10. M170\nG1 Y10.\nG40 G1 X-5.\nM30";
    refused_on(nc, &passive(170), 4, &["M170", "compensation", "G40"]);
}

#[test]
fn a_passive_m_code_outside_the_held_span_keeps_its_move() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0. M170\nG1 G41 X0. Y0. D1 F300\nG1 X10.\nG1 Y10.\nG40 G1 X-5. M170\nM30";
    let p = parse_in_time(nc, &passive(170)).unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<usize> = p.passive_m.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![2, 6], "both M170 events are kept: {:?}", p.passive_m);
}

// Third review of #4733: one rule for every event recorded against the move count (a dwell, a stop, a passive
// M code). It is tested where the event is recorded, after the block's motion, so the engage block and a G40 block
// with no XY motion are held blocks too, and the block whose XY move lays the span down is not.

#[test]
fn a_passive_m_code_on_the_engage_block_is_refused() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300 M170\nG1 X10.\nG1 Y10.\nG40 G1 X-5.\nM30";
    refused_on(nc, &passive(170), 3, &["M170", "compensation", "G40"]);
}

#[test]
fn a_passive_m_code_on_the_engage_block_after_a_g41_line_is_refused() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG41 D1\nG1 X0. Y0. F300 M170\nG1 X10.\nG1 Y10.\nG40 G1 X-5.\nM30";
    refused_on(nc, &passive(170), 4, &["M170", "compensation", "G40"]);
}

#[test]
fn a_passive_m_code_on_a_g40_block_with_no_xy_motion_is_refused() {
    // The moves stay held until the first XY line after the G40 (line 7).
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nG1 X10.\nG1 Y10.\nG40 M170\nG1 X-5.\nM30";
    refused_on(nc, &passive(170), 6, &["M170", "compensation", "G40"]);
}

#[test]
fn a_program_stop_on_the_engage_block_is_refused() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300 M0\nG1 X10.\nG1 Y10.\nG40 G1 X-5.\nM30";
    refused_on(nc, &with_d(&[(1, 1.0)]), 3, &["M0", "compensation", "G40"]);
}

#[test]
fn a_stop_on_the_block_that_lays_the_span_down_follows_the_last_move() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nG1 X10.\nG1 Y10.\nG40 G1 X-5. M0\nM30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.stops.len(), 1, "{:?}", p.stops);
    let s = &p.stops[0];
    let moves = p.sections[s.section].toolpath.moves.len();
    assert_eq!(s.after_move, moves.checked_sub(1), "the stop follows the cancel move, the last of the section");
}

#[test]
fn a_dwell_inside_a_held_span_is_refused() {
    // A G4 block has no motion of its own: it is recorded while the moves of lines 4 and 6 are held.
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nG1 X10.\nG4 P1.\nG1 Y10.\nG40 G1 X-5.\nM30";
    refused_on(nc, &with_d(&[(1, 1.0)]), 5, &["dwell", "compensation", "G40"]);
}

/// An A index turn inside a held span: the A90 on line 5 turns the part while G41 holds the moves of lines 4 and 6
/// (#4733, fourth review). The held moves would be laid down in a section of the old A index.
const A_TURN: &str = "G21 G90 G17 G54\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nG1 X10.\nG0 A90.\nG1 Y10.\nG40 G1 X-5.\nM30";

fn with_a_and_d() -> ParseOptions {
    ParseOptions { indexed_a: Some(camcraft_gcode::IndexedA { reversed: false }), ..with_d(&[(1, 1.0)]) }
}

#[test]
fn an_a_index_turn_inside_a_held_span_is_refused() {
    refused_on(A_TURN, &with_a_and_d(), 5, &["A index", "compensation", "G41", "G40"]);
}

#[test]
fn the_same_a_index_turn_outside_the_held_span_starts_a_new_section() {
    let nc = A_TURN.replace("G0 A90.\nG1 Y10.\nG40 G1 X-5.", "G1 Y10.\nG40 G1 X-5.\nG0 A90.\nG1 X0.");
    let p = parse_in_time(&nc, &with_a_and_d()).unwrap_or_else(|e| panic!("A90 after the span is read: {e}"));
    assert_eq!(p.sections.len(), 2, "the A90 after G40 starts a section");
    assert_eq!(p.sections[1].index_a, Some(90.0), "the new section stands at A90");
}

/// Compensation at an A index other than 0 (#4733, fifth review): compensation makes arcs at the outside corners, and
/// only lines are turned into the part frame of an A index (#5091). The probe of the review: the contour is read at
/// A90 under G42, so its corner arcs would keep the XY plane and the XY centre. It is refused on the G42 line.
const AT_A90: &str = "G21 G90 G17\nG0 A90.\nG0 X5. Y-5. Z0.\nG1 G42 X5. Y0. D1 F300\nX10.\nY10.\nX0.\nY0.\nX5.\nG40 X5. Y-5.\nM30";

#[test]
fn compensation_at_an_a_index_is_refused_on_its_g42_line() {
    refused_on(AT_A90, &with_a_and_d(), 4, &["G42", "A90", "compensation", "only lines"]);
}

#[test]
fn compensation_at_an_a_index_is_refused_at_radius_0_too() {
    // At radius 0 no corner arc is made, but the rule is the A index, not the radius.
    let opts = ParseOptions { indexed_a: Some(camcraft_gcode::IndexedA { reversed: false }), ..with_d(&[(1, 0.0)]) };
    refused_on(AT_A90, &opts, 4, &["G42", "A90"]);
}

#[test]
fn an_a_index_turn_between_g41_and_its_engage_is_refused_on_the_turn() {
    // G41 is armed on line 3 at A0; the A90 on line 4 turns the part before the engage move of line 5.
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG41 D1\nG0 A90.\nG1 X0. Y0. F300\nG1 X10.\nG40 G1 X10. Y-5.\nM30";
    refused_on(nc, &with_a_and_d(), 4, &["G41", "A90", "compensation"]);
}

#[test]
fn the_same_contour_at_a0_is_read() {
    let nc = AT_A90.replace("G0 A90.\n", "G0 A0.\n");
    let p = parse_in_time(&nc, &with_a_and_d()).unwrap_or_else(|e| panic!("the contour at A0 is read: {e}"));
    let arcs = p.sections.iter().flat_map(|s| s.toolpath.moves.iter()).filter(|m| m.arc.is_some()).count();
    assert!(arcs >= 4, "the four outside corners are arcs at A0, got {arcs}");
}

#[test]
fn compensation_after_the_index_is_back_at_a0_is_read() {
    let nc = AT_A90.replace("G0 X5. Y-5. Z0.\n", "G0 A0.\nG0 X5. Y-5. Z0.\n");
    let p = parse_in_time(&nc, &with_a_and_d()).unwrap_or_else(|e| panic!("compensation back at A0 is read: {e}"));
    assert_eq!(p.sections.last().and_then(|s| s.index_a), None, "the contour stands at A0");
}
