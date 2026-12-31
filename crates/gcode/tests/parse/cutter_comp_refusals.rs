//! Cutter radius compensation refusals (#2223): each invalid G41/G42/G40 transition is refused by its 1-based line.
//! Provenance: G40/G41/G42 rules from RS-274/NGC (NISTIR 6556 §3.5.16) and ISO 6983; gouge conditions are plain
//! offset geometry. The contours are invented round numbers.

use camcraft_gcode::{CutterRadii, ParseOptions};

use crate::cutter_comp::with_d;
use crate::parse_in_time;

/// Parse `nc` under `opts` and assert a refusal on `line` whose text names each of `words`.
fn assert_refused(nc: &str, opts: &ParseOptions, line: usize, words: &[&str]) {
    let err = match parse_in_time(nc, opts) {
        Ok(p) => panic!("expected a refusal on line {line} for {nc:?}, got {} sections", p.sections.len()),
        Err(e) => e,
    };
    assert_eq!(err.line(), line, "wrong line: {err}");
    let msg = err.to_string();
    for w in words {
        assert!(msg.contains(w), "'{msg}' does not name '{w}'");
    }
}

#[test]
fn an_arc_engage_is_refused_on_its_line() {
    let nc = "G21 G90 G17\nG0 X20. Y0. Z0.\nG3 G41 X0. Y20. I-20. J0. D1 F300\nG40 G1 X0. Y30.\nM30";
    assert_refused(nc, &with_d(&[(1, 2.0)]), 3, &["G41", "G0 or G1"]);
}

#[test]
fn an_arc_cancel_is_refused_on_its_line() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G42 X0. Y0. D1 F300\nX10.\nG2 G40 X20. Y0. I5. J0.\nM30";
    assert_refused(nc, &with_d(&[(1, 2.0)]), 5, &["G40", "G0 or G1"]);
}

#[test]
fn a_compensation_change_inside_a_canned_cycle_is_refused() {
    let opts = with_d(&[(1, 2.0)]);
    let in_cycle = "G21 G90 G17\nG0 X0. Y0. Z10.\nG81 X0. Y0. Z-5. R2. F100\nG41 X10. Y0. D1\nG80\nM30";
    assert_refused(in_cycle, &opts, 4, &["G41", "canned cycle"]);
    let same_block = "G21 G90 G17\nG0 X0. Y0. Z10.\nG81 G42 X0. Y0. Z-5. R2. D1 F100\nG80\nM30";
    assert_refused(same_block, &opts, 3, &["G42", "canned cycle"]);
    let cycle_in_comp = "G21 G90 G17\nG0 X0. Y-5. Z10.\nG1 G41 X0. Y0. D1 F300\nG81 X10. Y0. Z-5. R2.\nM30";
    assert_refused(cycle_in_comp, &opts, 4, &["canned cycle", "compensation"]);
}

#[test]
fn a_g18_or_g19_arc_with_compensation_active_is_refused() {
    let opts = with_d(&[(1, 2.0)]);
    let xz = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nG18 G2 X20. Z0. I5. K0.\nM30";
    assert_refused(xz, &opts, 5, &["G18"]);
    let yz = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nG19 G3 Y10. Z0. J5. K0.\nM30";
    assert_refused(yz, &opts, 5, &["G19"]);
}

#[test]
fn an_unset_d_register_and_a_missing_radius_are_refused() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D7 F300\nX10.\nG40 Y-5.\nM30";
    assert_refused(nc, &with_d(&[(1, 2.0)]), 3, &["D7", "unset"]);
    let no_d = "G21 G90 G17\nT2 M6\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. F300\nX10.\nG40 Y-5.\nM30";
    assert_refused(no_d, &ParseOptions::default(), 4, &["G41", "T2"]);
}

#[test]
fn a_negative_d_register_or_tool_radius_is_refused() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G42 X0. Y0. D1 F300\nX10.\nG40 Y-5.\nM30";
    assert_refused(nc, &with_d(&[(1, -2.0)]), 3, &["D1", "negative"]);
    let no_d = "G21 G90 G17\nT2 M6\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. F300\nX10.\nG40 Y-5.\nM30";
    let opts = ParseOptions {
        cutter_radii: CutterRadii { d_registers: Vec::new(), tool_radii: vec![(2, -1.0)] },
        ..Default::default()
    };
    assert_refused(no_d, &opts, 4, &["T2", "negative"]);
}

/// A 20 x 1 slot under G41 with r = 2: the offset of the 1 mm side runs from Y 2 down to
/// Y -1, against its own direction. That is a gouge, refused on the line of that side.
#[test]
fn a_segment_too_short_for_the_radius_is_refused_as_a_gouge() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
X20.
Y1.
X0.
G40 Y-5.
M30";
    assert_refused(nc, &with_d(&[(1, 2.0)]), 5, &["gouge", "reverses"]);
}

/// A counter-clockwise arc of radius 1 under G41 puts a 2 mm cutter on its inside: a gouge.
#[test]
fn an_inside_arc_smaller_than_the_radius_is_refused_as_a_gouge() {
    let nc = "G21 G90 G17\nG0 X1. Y-5. Z0.\nG1 G41 X1. Y0. D1 F300\nG3 X-1. Y0. I-1. J0.\nG1 G40 X-1. Y-5.\nM30";
    assert_refused(nc, &with_d(&[(1, 2.0)]), 4, &["gouge", "arc radius"]);
}

#[test]
fn an_engage_or_cancel_shorter_than_the_radius_is_refused() {
    let opts = with_d(&[(1, 2.0)]);
    let engage = "G21 G90 G17\nG0 X0. Y-1. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nG40 Y-5.\nM30";
    assert_refused(engage, &opts, 3, &["G41", "shorter than the cutter radius"]);
    let cancel = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nG40 Y-1.\nM30";
    assert_refused(cancel, &opts, 5, &["G40", "shorter than the cutter radius"]);
}

#[test]
fn a_program_that_ends_with_compensation_active_is_refused() {
    let opts = with_d(&[(1, 2.0)]);
    let m30 = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nM30";
    assert_refused(m30, &opts, 5, &["M30", "G40"]);
    let eof = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.";
    assert_refused(eof, &opts, 4, &["G40"]);
}

#[test]
fn a_side_change_or_a_tool_change_with_compensation_active_is_refused() {
    let opts = with_d(&[(1, 2.0)]);
    let side = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nG42 X10.\nG40 Y-5.\nM30";
    assert_refused(side, &opts, 4, &["G42", "G40"]);
    let tool = "G21 G90 G17\nT1 M6\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nT2 M6\nX10.\nG40 Y-5.\nM30";
    assert_refused(tool, &opts, 5, &["compensation"]);
}

/// A line out along X and back to (0, 0.005): a turn of pi less 5e-4 rad, a cusp of two
/// straight lines. Under G41 (r = 1) the cutter is in the thin space between them, and the
/// offset lines meet about 4000 mm back: the second line reverses, a gouge.
#[test]
fn a_cusp_between_two_lines_too_thin_for_the_cutter_is_refused_as_a_gouge() {
    let nc = "G21 G90 G17\nG0 X0. Y-5. Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nX0. Y0.005\nG40 X-5.\nM30";
    assert_refused(nc, &with_d(&[(1, 1.0)]), 4, &["gouge", "reverses"]);
}
