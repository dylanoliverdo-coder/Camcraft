//! Cutter radius compensation (#2223): G41/G42 part contours expand to cutter-centre moves, G40 cancels.
//! Provenance: G40/G41/G42 from RS-274/NGC (NISTIR 6556 §3.5.16) and ISO 6983; the start-up and cancel
//! blocks and the corner rule are general machining knowledge. Each expected point is closed-form
//! geometry worked by hand (offset lines, offset circles, their intersections), never parser output.
//! Gate map: covers camcraft_gcode::{comp, comp_offset}.

use camcraft_cl::cl::{CompSide, Move};
use camcraft_gcode::{CutterRadii, ParseOptions, ParsedProgram, ReferencePositions};
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

const TOL: f64 = 1e-6;

/// One expected cutter-centre move: its NC line, its XY end points and, for an arc,
/// its XY centre and its sense (`true` = counter-clockwise, G3).
pub struct Want {
    pub line: usize,
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub arc: Option<((f64, f64), bool)>,
}

pub fn line(line: usize, from: (f64, f64), to: (f64, f64)) -> Want {
    Want { line, from, to, arc: None }
}

pub fn arc(line: usize, from: (f64, f64), to: (f64, f64), centre: (f64, f64), ccw: bool) -> Want {
    Want { line, from, to, arc: Some((centre, ccw)) }
}

/// Options with the `D` registers `(number, radius mm)`.
pub fn with_d(registers: &[(u32, f64)]) -> ParseOptions {
    ParseOptions {
        cutter_radii: CutterRadii { d_registers: registers.to_vec(), tool_radii: Vec::new() },
        ..Default::default()
    }
}

fn near(a: (f64, f64), b: Point3) -> bool {
    (a.0 - b.x).abs() <= TOL && (a.1 - b.y).abs() <= TOL
}

/// The moves on lines `first..=last`, in order, with their lines, from every section.
fn moves_between(p: &ParsedProgram, first: usize, last: usize) -> Vec<(usize, Move)> {
    p.sections
        .iter()
        .flat_map(|s| s.toolpath.moves.iter().zip(&s.move_lines))
        .filter(|(_, l)| (first..=last).contains(*l))
        .map(|(m, l)| (*l, *m))
        .collect()
}

/// Assert the moves on lines `first..=last` are exactly `want`, in order.
pub fn assert_centre_path(p: &ParsedProgram, first: usize, last: usize, want: &[Want]) {
    let got = moves_between(p, first, last);
    let show: Vec<String> = got
        .iter()
        .map(|(l, m)| format!("L{l} ({:.4},{:.4})->({:.4},{:.4}) arc {:?}", m.from.x, m.from.y, m.to.x, m.to.y, m.arc))
        .collect();
    assert_eq!(got.len(), want.len(), "move count on lines {first}..={last}: {show:#?}");
    for (i, ((l, m), w)) in got.iter().zip(want).enumerate() {
        assert_eq!(*l, w.line, "move {i} line: {show:#?}");
        assert!(near(w.from, m.from) && near(w.to, m.to), "move {i} ends: want {:?}->{:?}, {show:#?}", w.from, w.to);
        match (w.arc, m.arc) {
            (None, None) => {}
            (Some((c, ccw)), Some(a)) => {
                assert!((c.0 - a.center.x).abs() <= TOL && (c.1 - a.center.y).abs() <= TOL, "move {i} centre: {show:#?}");
                assert_eq!(ccw, a.ccw, "move {i} sense: {show:#?}");
            }
            _ => panic!("move {i}: arc kind differs: {show:#?}"),
        }
    }
}

/// A pocket wall: a 20 x 20 square, counter-clockwise, G41 (the cutter on the inside).
/// Each inside corner is the intersection of the offset lines: X 2..18, Y 2..18 for r = 2.
#[test]
fn square_pocket_g41_offsets_inward_by_the_d_register() {
    let nc = "\
G21 G90 G17
G0 X10. Y5. Z0.
G1 G41 X10. Y0. D1 F300
X20.
Y20.
X0.
Y0.
X10.
G40 X10. Y5.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 2.0)])).expect("pocket wall under G41");
    assert_centre_path(&p, 3, 9, &[
        line(3, (10.0, 5.0), (10.0, 2.0)),
        line(4, (10.0, 2.0), (18.0, 2.0)),
        line(5, (18.0, 2.0), (18.0, 18.0)),
        line(6, (18.0, 18.0), (2.0, 18.0)),
        line(7, (2.0, 18.0), (2.0, 2.0)),
        line(8, (2.0, 2.0), (10.0, 2.0)),
        line(9, (10.0, 2.0), (10.0, 5.0)),
    ]);
}

/// An island: a 10 x 10 square, counter-clockwise, G42 (the cutter on the outside).
/// Each outside corner is a counter-clockwise arc of radius r = 1 about the part corner.
#[test]
fn square_island_g42_offsets_outward_with_corner_arcs() {
    let nc = "\
G21 G90 G17
G0 X5. Y-5. Z0.
G1 G42 X5. Y0. D2 F300
X10.
Y10.
X0.
Y0.
X5.
G40 X5. Y-5.
M30";
    let p = parse_in_time(nc, &with_d(&[(2, 1.0)])).expect("island under G42");
    assert_centre_path(&p, 3, 9, &[
        line(3, (5.0, -5.0), (5.0, -1.0)),
        line(4, (5.0, -1.0), (10.0, -1.0)),
        arc(4, (10.0, -1.0), (11.0, 0.0), (10.0, 0.0), true),
        line(5, (11.0, 0.0), (11.0, 10.0)),
        arc(5, (11.0, 10.0), (10.0, 11.0), (10.0, 10.0), true),
        line(6, (10.0, 11.0), (0.0, 11.0)),
        arc(6, (0.0, 11.0), (-1.0, 10.0), (0.0, 10.0), true),
        line(7, (-1.0, 10.0), (-1.0, 0.0)),
        arc(7, (-1.0, 0.0), (0.0, -1.0), (0.0, 0.0), true),
        line(8, (0.0, -1.0), (5.0, -1.0)),
        line(9, (5.0, -1.0), (5.0, -5.0)),
    ]);
    let span = &p.sections[0].toolpath.comps;
    assert_eq!(span.len(), 1, "one compensated span");
    assert_eq!((span[0].side, span[0].radius, span[0].wear), (CompSide::Right, 1.0, false));
    assert!(span[0].is_sane(&p.sections[0].toolpath.moves));
}

/// Line to arc on an inside corner, arc to line on an outside corner (G41, r = 2).
/// The line y = 2 meets the offset circle about (20, 0) of radius 12 at x = 20 - sqrt(140).
#[test]
fn line_arc_inside_corner_meets_and_arc_line_outside_corner_rolls() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
X10.
G2 X20. Y10. I10. J0.
G1 Y-5.
G40 X30.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 2.0)])).expect("line and arc corners");
    let x = 20.0 - 140.0_f64.sqrt();
    assert_centre_path(&p, 3, 7, &[
        line(3, (0.0, -5.0), (0.0, 2.0)),
        line(4, (0.0, 2.0), (x, 2.0)),
        arc(5, (x, 2.0), (20.0, 12.0), (20.0, 0.0), false),
        arc(5, (20.0, 12.0), (22.0, 10.0), (20.0, 10.0), false),
        line(6, (22.0, 10.0), (22.0, -5.0)),
        line(7, (22.0, -5.0), (30.0, -5.0)),
    ]);
}

/// Arc to arc, G41: the inside corner is the intersection of the circle about (0, 0) of
/// radius 8 and the circle about (-10, 10) of radius 12: x = sqrt(23) - 3, y = x + 6.
#[test]
fn arc_arc_inside_corner_is_the_intersection_of_the_offset_circles() {
    let nc = "\
G21 G90 G17
G0 X20. Y0. Z0.
G1 G41 X10. Y0. D1 F300
G3 X0. Y10. I-10. J0.
G2 X-10. Y0. I-10. J0.
G1 G40 X-10. Y-10.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 2.0)])).expect("arc to arc inside");
    let x = 23.0_f64.sqrt() - 3.0;
    assert_centre_path(&p, 3, 6, &[
        line(3, (20.0, 0.0), (8.0, 0.0)),
        arc(4, (8.0, 0.0), (x, x + 6.0), (0.0, 0.0), true),
        arc(5, (x, x + 6.0), (-10.0, -2.0), (-10.0, 10.0), false),
        line(6, (-10.0, -2.0), (-10.0, -10.0)),
    ]);
}

/// The same arcs under G42: the corner at (0, 10) is outside and rolls about it.
#[test]
fn arc_arc_outside_corner_rolls_about_the_part_corner() {
    let nc = "\
G21 G90 G17
G0 X20. Y0. Z0.
G1 G42 X10. Y0. D1 F300
G3 X0. Y10. I-10. J0.
G2 X-10. Y0. I-10. J0.
G1 G40 X-10. Y-10.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 2.0)])).expect("arc to arc outside");
    assert_centre_path(&p, 3, 6, &[
        line(3, (20.0, 0.0), (12.0, 0.0)),
        arc(4, (12.0, 0.0), (0.0, 12.0), (0.0, 0.0), true),
        arc(4, (0.0, 12.0), (-2.0, 10.0), (0.0, 10.0), true),
        arc(5, (-2.0, 10.0), (-10.0, 2.0), (-10.0, 10.0), false),
        line(6, (-10.0, 2.0), (-10.0, -10.0)),
    ]);
}

/// Engage and cancel: the G41 block ends perpendicular to the start of the first contour
/// block, the G40 block starts perpendicular to the end of the last, and Z rides each block.
/// A G41 block with no XY motion engages on the next XY line; a Z-only block keeps the offset.
#[test]
fn engage_and_cancel_ride_their_own_blocks_and_z_only_blocks_keep_the_offset() {
    let nc = "\
G21 G90 G17
G0 X0. Y-6. Z5.
G41 D1
G1 X0. Y0. Z-1. F300
X10.
Z-2.
X20.
G40 X20. Y-6. Z5.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 3.0)])).expect("engage, Z-only block, cancel");
    let moves = moves_between(&p, 4, 8);
    let ends: Vec<(usize, Point3, Point3)> = moves.iter().map(|(l, m)| (*l, m.from, m.to)).collect();
    let want = [
        (4, Point3::new(0.0, -6.0, 5.0), Point3::new(0.0, 3.0, -1.0)),
        (5, Point3::new(0.0, 3.0, -1.0), Point3::new(10.0, 3.0, -1.0)),
        (6, Point3::new(10.0, 3.0, -1.0), Point3::new(10.0, 3.0, -2.0)),
        (7, Point3::new(10.0, 3.0, -2.0), Point3::new(20.0, 3.0, -2.0)),
        (8, Point3::new(20.0, 3.0, -2.0), Point3::new(20.0, -6.0, 5.0)),
    ];
    assert_eq!(ends.len(), want.len(), "{ends:#?}");
    for (g, w) in ends.iter().zip(&want) {
        assert_eq!(g.0, w.0, "{ends:#?}");
        let (a, b) = (g.1 - w.1, g.2 - w.2);
        let d = a.dot(a).sqrt().max(b.dot(b).sqrt());
        assert!(d <= TOL, "{ends:#?}");
    }
    assert!(moves.iter().all(|(_, m)| m.arc.is_none()), "a straight contour gets no corner arc");
}

/// No D word: the bound radius of the active tool is the offset.
#[test]
fn without_a_d_word_the_bound_tool_radius_is_used() {
    let nc = "\
G21 G90 G17
T4 M6
G0 X5. Y-5. Z0.
G1 G41 X5. Y0. F300
X0.
G40 X0. Y-5.
M30";
    let opts = ParseOptions {
        cutter_radii: CutterRadii { d_registers: Vec::new(), tool_radii: vec![(4, 1.5)] },
        ..Default::default()
    };
    let p = parse_in_time(nc, &opts).expect("tool radius binding");
    assert_centre_path(&p, 4, 6, &[
        line(4, (5.0, -5.0), (5.0, -1.5)),
        line(5, (5.0, -1.5), (0.0, -1.5)),
        line(6, (0.0, -1.5), (0.0, -5.0)),
    ]);
}

/// CamCraft's own Fanuc golden: the 10 x 10 box, clockwise, G41 D01 with a 6 mm end mill
/// (r = 3). The centre runs 3 mm outside with a quarter arc about each corner, on two levels.
#[test]
fn the_contour_control_comp_golden_expands_to_the_cutter_centre() {
    let nc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../app/tests/golden/nc/contour_control_comp.nc"));
    let opts = ParseOptions { references: ReferencePositions::zero(), ..with_d(&[(1, 3.0)]) };
    let p = parse_in_time(nc, &opts).expect("the golden parses under compensation");
    for (engage, z) in [(14, 2.5), (24, 0.0)] {
        let path = &[
            line(engage, (5.0, -9.0), (5.0, -3.0)),
            line(engage + 1, (5.0, -3.0), (0.0, -3.0)),
            arc(engage + 1, (0.0, -3.0), (-3.0, 0.0), (0.0, 0.0), false),
            line(engage + 2, (-3.0, 0.0), (-3.0, 10.0)),
            arc(engage + 2, (-3.0, 10.0), (0.0, 13.0), (0.0, 10.0), false),
            line(engage + 3, (0.0, 13.0), (10.0, 13.0)),
            arc(engage + 3, (10.0, 13.0), (13.0, 10.0), (10.0, 10.0), false),
            line(engage + 4, (13.0, 10.0), (13.0, 0.0)),
            arc(engage + 4, (13.0, 0.0), (10.0, -3.0), (10.0, 0.0), false),
            line(engage + 5, (10.0, -3.0), (5.0, -3.0)),
            line(engage + 6, (5.0, -3.0), (5.0, -9.0)),
        ];
        assert_centre_path(&p, engage, engage + 6, path);
        let level = moves_between(&p, engage, engage + 6);
        assert!(level.iter().all(|(_, m)| (m.from.z - z).abs() <= TOL && (m.to.z - z).abs() <= TOL));
    }
    // #6320: the G43 block's rapid comes before the spindle start, in a section of its own.
    let cut = p.sections.iter().find(|s| s.move_lines.contains(&14)).expect("the cut's section");
    let comps = &cut.toolpath.comps;
    assert_eq!(comps.len(), 2, "one span per level");
    for c in comps {
        assert_eq!((c.side, c.radius), (CompSide::Left, 3.0));
        assert!(c.is_sane(&cut.toolpath.moves));
        assert!(c.programmed.iter().any(|m| near((10.0, 10.0), m.to)), "the part corner rides the span");
    }
}

#[test]
fn g40_z_retract_followed_by_m30_retracts_at_offset_xy_and_ends_cleanly() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("G40 Z-only retract before M30 must succeed");
    assert_centre_path(&p, 3, 6, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (9.0, 10.0)),
    ]);
    let retract = moves_between(&p, 6, 6);
    assert_eq!(retract.len(), 1);
    assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
    let tp = &p.sections[0].toolpath;
    assert!(tp.comps.is_empty(), "Z-only retract before M30 has no XY cancel, so no CompSpan is recorded");
    assert_eq!(
        tp.notes,
        vec!["compensation: G40 on a Z-only retract before program end has no XY cancel move - programmed contour span omitted"]
    );
}

#[test]
fn g40_z_retract_followed_by_xy_move_retracts_at_offset_xy_then_cancels() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.
G0 X15. Y15.
M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("G40 Z-only retract then XY cancel");
    assert_centre_path(&p, 3, 7, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (9.0, 10.0)),
        line(7, (9.0, 10.0), (15.0, 15.0)),
    ]);
    let retract = moves_between(&p, 6, 6);
    assert_eq!(retract.len(), 1);
    assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
    let tp = &p.sections[0].toolpath;
    assert_eq!(tp.comps.len(), 1, "XY cancel after G40 Z retract records the CompSpan");
    assert!(tp.comps[0].is_sane(&tp.moves));
    assert!(tp.notes.is_empty(), "unexpected notes: {:?}", tp.notes);
}

#[test]
fn g40_z_retract_followed_by_arc_is_refused_by_line() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.
G3 X15. Y15. I0. J5.
M30";
    let err = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect_err("arc cancel after G40 Z retract must be refused");
    assert_eq!(err.line(), 7, "{err}");
}

#[test]
fn g40_z_retract_same_block_m30_retracts_at_offset_xy() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25. M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("same-block G40 Z retract + M30 must succeed");
    assert_centre_path(&p, 3, 6, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (9.0, 10.0)),
    ]);
    let retract = moves_between(&p, 6, 6);
    assert_eq!(retract.len(), 1);
    assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
    let tp = &p.sections[0].toolpath;
    assert!(tp.comps.is_empty());
    assert_eq!(
        tp.notes,
        vec!["compensation: G40 on a Z-only retract before program end has no XY cancel move - programmed contour span omitted"]
    );
}

#[test]
fn g40_z_retract_followed_by_m2_or_eof_retracts_at_offset_xy() {
    let body = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 Z25.";
    for nc in [format!("{body}\nM2"), body.to_string()] {
        let p = parse_in_time(&nc, &with_d(&[(1, 1.0)])).expect("G40 Z-only retract before M2/EOF");
        assert_centre_path(&p, 3, 6, &[
            line(3, (0.0, -5.0), (0.0, 1.0)),
            line(4, (0.0, 1.0), (9.0, 1.0)),
            line(5, (9.0, 1.0), (9.0, 10.0)),
            line(6, (9.0, 10.0), (9.0, 10.0)),
        ]);
        let retract = moves_between(&p, 6, 6);
        assert_eq!(retract.len(), 1);
        assert!((retract[0].1.from.z - 0.0).abs() <= TOL && (retract[0].1.to.z - 25.0).abs() <= TOL);
        let tp = &p.sections[0].toolpath;
        assert!(tp.comps.is_empty(), "Z-only retract before M2/EOF omits CompSpan");
        assert_eq!(
            tp.notes,
            vec!["compensation: G40 on a Z-only retract before program end has no XY cancel move - programmed contour span omitted"]
        );
    }
}

#[test]
fn g40_xy_cancel_same_block_m30_records_cancel_move_in_span() {
    let nc = "\
G21 G90 G17
G0 X0. Y-5. Z0.
G1 G41 X0. Y0. D1 F300
G1 X10.
G1 Y10.
G40 G0 X15. Y15. M30";
    let p = parse_in_time(nc, &with_d(&[(1, 1.0)])).expect("same-block G40 XY + M30");
    assert_centre_path(&p, 3, 6, &[
        line(3, (0.0, -5.0), (0.0, 1.0)),
        line(4, (0.0, 1.0), (9.0, 1.0)),
        line(5, (9.0, 1.0), (9.0, 10.0)),
        line(6, (9.0, 10.0), (15.0, 15.0)),
    ]);
    let tp = &p.sections[0].toolpath;
    assert_eq!(tp.comps.len(), 1, "same-block G40 XY + M30 records CompSpan");
    assert!(tp.comps[0].is_sane(&tp.moves));
    assert!(tp.notes.is_empty(), "unexpected notes: {:?}", tp.notes);
}
