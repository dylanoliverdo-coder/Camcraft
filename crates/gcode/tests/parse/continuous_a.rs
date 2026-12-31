//! A continuous A axis (#2224): with `ParseOptions::continuous_a`, an A word beside X, Y and Z turns
//! the part while the tool moves, and `G93` states the time of a block.
//! Provenance: RS-274/NGC (all axes of a line start and end together; F under G93 is one over the
//! minutes of its block); the rotation about X is the textbook one. The posted programs are our own
//! goldens (`crates/post/tests/script_rotary`), and their points and their feed of 600 mm/min are
//! written by hand from the job of their test. The other programs are made up.

use camcraft_cl::cl::{Move, MoveKind};
use camcraft_gcode::{AAngles, Dialect, GcodeError, IndexedA, ParseOptions, ParsedProgram, ReferencePositions};
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

fn turning(reversed: bool) -> ParseOptions {
    ParseOptions {
        dialect: Dialect { name: "grbl".to_string(), ..Dialect::rs274() },
        indexed_a: Some(IndexedA { reversed }),
        continuous_a: true,
        references: ReferencePositions { g53_origin: Some(Point3::new(0.0, 0.0, -150.0)), ..Default::default() },
        ..Default::default()
    }
}

fn ok(nc: &str) -> ParsedProgram {
    parse_in_time(nc, &turning(false)).unwrap_or_else(|e| panic!("refused {nc:?}: {e:?}"))
}

fn refused(nc: &str) -> GcodeError {
    parse_in_time(nc, &turning(false)).expect_err(nc)
}

/// Each move of NC line `line` with its A angles.
fn moves_of(p: &ParsedProgram, line: usize) -> Vec<(Move, AAngles)> {
    let at = |e: &camcraft_gcode::MoveLine| (p.sections[e.section].toolpath.moves[e.move_index], p.sections[e.section].a_angles[e.move_index]);
    p.line_map.entries.iter().filter(|e| e.line == line).map(at).collect()
}

/// The machine point (x, y, z) on the part at A `a`.
fn on_part([x, y, z]: [f64; 3], a: f64) -> Point3 {
    let (s, c) = a.to_radians().sin_cos();
    Point3::new(x, y * c - z * s, y * s + z * c)
}

fn dist(a: Point3, b: Point3) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// The distance from `p` to the line `a` to `b`.
fn off(p: Point3, a: Point3, b: Point3) -> f64 {
    let (d, q) = ([b.x - a.x, b.y - a.y, b.z - a.z], [p.x - a.x, p.y - a.y, p.z - a.z]);
    let l2: f64 = d.iter().map(|v| v * v).sum();
    let t = if l2 > 0.0 { (d.iter().zip(q).map(|(d, q)| d * q).sum::<f64>() / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, Point3::new(a.x + d[0] * t, a.y + d[1] * t, a.z + d[2] * t))
}

/// The angle (degrees) of the tool axis about X: 0 is upright.
fn lean(m: &Move) -> f64 {
    let [x, y, z] = m.axis.expect("a turning move states its tool axis");
    assert!(x.abs() < 1e-12);
    (-y).atan2(z).to_degrees()
}

#[test]
fn a_turning_line_is_the_curve_of_the_tool_on_the_part() {
    // A steep one, near the axis and far from it, one that also moves Y, and one with X only.
    let blocks: [([f64; 4], [f64; 4]); 4] = [
        ([0.0, 0.0, 20.0, 0.0], [30.0, 0.0, 20.0, 90.0]),
        ([0.0, 0.0, 300.0, 0.0], [5.0, 0.0, 250.0, -45.0]),
        ([0.0, 10.0, 5.0, 10.0], [1.0, -40.0, 8.0, 12.0]),
        ([0.0, 3.0, 4.0, 350.0], [100.0, 3.0, 4.0, 370.0]),
    ];
    for (from, to) in blocks {
        let words = |w: [f64; 4]| format!("X{} Y{} Z{} A{}", w[0], w[1], w[2], w[3]);
        let p = ok(&format!("G21 G90 G54\nG0 {}\nG1 {} F200.\n", words(from), words(to)));
        let cut = moves_of(&p, 3);
        let at = |u: f64| {
            let v: Vec<f64> = (0..4).map(|k| from[k] + (to[k] - from[k]) * u).collect();
            on_part([v[0], v[1], v[2]], v[3])
        };
        let n = cut.len();
        assert_eq!((cut[0].1.from_deg, cut[n - 1].1.to_deg), (from[3], to[3]));
        for (i, (m, a)) in cut.iter().enumerate() {
            assert_eq!((m.kind, m.feed), (MoveKind::Feed, Some(200.0)));
            assert!(i == 0 || cut[i - 1].1.to_deg == a.from_deg && cut[i - 1].0.to == m.from, "one chain");
            assert!((a.to_deg - a.from_deg).abs() <= 1.0 + 1e-9, "{a:?}");
            let mid = 0.5 * (a.from_deg + a.to_deg);
            assert!(((lean(m) - mid + 180.0).rem_euclid(360.0) - 180.0).abs() < 1e-6, "{a:?} leans {}", lean(m));
            // The true curve inside this short line, from its own ends.
            for k in 0..=10 {
                #[allow(clippy::cast_precision_loss)]
                let u = (i as f64 + f64::from(k) / 10.0) / n as f64;
                assert!(off(at(u), m.from, m.to) <= 0.005 + 1e-9, "{from:?} to {to:?}: {} off at {u}", off(at(u), m.from, m.to));
            }
        }
        assert!(dist(cut[0].0.from, at(0.0)) < 1e-9 && dist(cut[n - 1].0.to, at(1.0)) < 1e-9);
    }
}

#[test]
fn a_reversed_a_turns_the_part_the_other_way() {
    let nc = "G21 G90\nG0 X0 Y0 Z20.\nG1 X30. A90. F200.\n";
    let end = |r: bool| moves_of(&parse_in_time(nc, &turning(r)).expect("read"), 3).pop().expect("a move");
    let ((m, a), (back, back_a)) = (end(false), end(true));
    assert!(dist(m.to, Point3::new(30.0, -20.0, 0.0)) < 1e-9 && dist(back.to, Point3::new(30.0, 20.0, 0.0)) < 1e-9);
    assert_eq!((a, a.to_deg), (back_a, 90.0), "the angles are the words of the program");
    assert!((lean(&m) + lean(&back)).abs() < 1e-9);
}

#[test]
fn a_move_after_the_turn_holds_its_angle_and_a0_is_the_3_axis_case() {
    let p = ok("G21 G90\nG0 X0 Y0 Z20.\nG1 X10. A90. F200.\nG1 X20.\nG1 X20.\nG1 A0.\nG1 X30.\nG2 X40. I5. J0.\nG81 X50. Y0 Z-3. R2.\nG80\n");
    let held = moves_of(&p, 4);
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].1, AAngles { from_deg: 90.0, to_deg: 90.0 });
    assert!(dist(held[0].0.to, Point3::new(20.0, -20.0, 0.0)) < 1e-9 && (lean(&held[0].0) - 90.0).abs() < 1e-9);
    assert!(moves_of(&p, 5).is_empty(), "no motion is no move");
    assert_eq!(p.sections.len(), 1, "a turn starts no section");
    assert!(p.index_turns.is_empty() && p.sections[0].index_a.is_none());
    for line in [7, 8, 9] {
        for (m, a) in moves_of(&p, line) {
            assert_eq!((m.axis, a), (None, AAngles { from_deg: 0.0, to_deg: 0.0 }), "line {line}");
        }
    }
    assert!(moves_of(&p, 8).iter().all(|(m, _)| m.arc.is_some()));
}

#[test]
fn a_hole_or_an_arc_right_after_the_turn_back_to_a0_is_upright() {
    for (block, moves) in [("G81 X0 Y0 Z-3. R2. F200.", 3), ("G81 X5. Y0 Z-3. R2. F200.", 4), ("G2 X10. I5. J0 F200.", 1)] {
        let p = ok(&format!("G21 G90\nG0 X0 Y0 Z20.\nG0 A7.\nG0 A0.\n{block}\n"));
        let cut = moves_of(&p, 5);
        assert!(cut.len() >= moves, "{block}: {cut:?}");
        assert!(cut.iter().all(|(m, a)| m.axis.is_none() && *a == AAngles { from_deg: 0.0, to_deg: 0.0 }), "{block}: {cut:?}");
    }
}

#[test]
fn a_section_that_starts_at_an_angle_starts_on_the_part() {
    let p = ok("G21 G90 S1000 M3\nG0 X0 Y0 Z20. A90.\nS2000\nG1 X10. F200.\nG1 A91.\n");
    assert_eq!(p.sections.len(), 2, "the spindle speed starts it");
    let (m, a) = moves_of(&p, 4)[0];
    assert!(dist(m.from, Point3::new(0.0, -20.0, 0.0)) < 1e-9 && dist(m.to, Point3::new(10.0, -20.0, 0.0)) < 1e-9, "{m:?}");
    assert_eq!(a.from_deg, 90.0);
    assert_eq!(moves_of(&p, 5)[0].1.from_deg, 90.0);
}

#[test]
fn an_a_alone_is_a_motion_and_the_words_can_be_incremental_and_wound() {
    // The tool stands in the part: the turn cuts a ring, so it is no index.
    let p = ok("G21 G90\nG0 X0 Y0 Z20.\nG1 A720. F200.\nG91\nG1 A-30. X1.\n");
    let ring = moves_of(&p, 3);
    assert_eq!((ring.len(), ring[719].1.to_deg), (720, 720.0));
    assert!(ring.iter().all(|(m, _)| (m.to.y.hypot(m.to.z) - 20.0).abs() < 1e-9 && m.to.x == 0.0));
    let back = moves_of(&p, 5).pop().expect("a move");
    assert_eq!(back.1.to_deg, 690.0);
    assert!(dist(back.0.to, on_part([1.0, 0.0, 20.0], -30.0)) < 1e-9);
    // A block to the point where the turn ended moves nothing.
    assert!(moves_of(&ok("G21 G90\nG0 X0 Y0 Z20.\nG1 A7. F200.\nG1 X0.\n"), 4).is_empty());
    // A rapid turns too, with no feed.
    assert!(moves_of(&ok("G21 G90\nG0 X0 Y0 Z20.\nG0 X5. A3.\n"), 3).iter().all(|(m, _)| m.kind == MoveKind::Rapid && m.feed.is_none()));
}

/// The goldens of `grbl_turning_a` (#8076 slice 2) and of `fluidnc_a` (slice 4).
const POSTED: [&str; 2] = [
    include_str!("../../../post/tests/script_rotary/grbl_turning_a/turning.nc"),
    include_str!("../../../post/tests/script_rotary/fluidnc_a/turning.nc"),
];

#[test]
fn a_posted_g93_program_reads_back_to_its_cuts_and_its_feed() {
    let radial = |x: f64, r: f64, a: f64| on_part([x, 0.0, r], a);
    // The feeds of the operation: a helix, a ring, a line with no turn, one long turn, and a second pass.
    let mut want = vec![radial(0.0, 20.0, -90.0)];
    want.extend((1..=6).map(|i| radial(f64::from(i), 20.0, -90.0 + 4.0 * f64::from(i))));
    want.extend((1..=5).map(|i| radial(6.0, 20.0, -66.0 + 2.0 * f64::from(i))));
    want.extend([radial(16.0, 20.0, -56.0), radial(30.0, 18.0, -40.0), radial(30.0, 30.0, -40.0)]);
    want.extend([radial(0.0, 20.0, 40.0), radial(2.0, 20.0, 43.0)]);
    for nc in POSTED {
        let p = ok(nc);
        let cuts: Vec<(usize, Move, AAngles)> = (1..=nc.lines().count())
            .flat_map(|l| moves_of(&p, l).into_iter().map(move |(m, a)| (l, m, a)))
            .filter(|(_, m, _)| m.kind == MoveKind::Feed)
            .collect();
        let mut from = 0;
        for w in &want {
            let at = cuts[from..].iter().position(|(_, m, _)| dist(m.to, *w) < 2e-3);
            from += 1 + at.unwrap_or_else(|| panic!("{w:?} is not met in order after {from}"));
        }
        // The cut of 600 mm/min: the length of each G93 block on the part over its time.
        let turned: Vec<usize> = cuts.iter().filter(|(_, _, a)| a.from_deg != a.to_deg).map(|(l, ..)| *l).collect();
        assert!(turned.len() > 40, "the program turns in its cuts: {turned:?}");
        for line in turned {
            let block: Vec<_> = cuts.iter().filter(|(l, ..)| *l == line).collect();
            let minutes: f64 = block.iter().map(|(_, m, _)| dist(m.from, m.to) / m.feed.expect("a feed")).sum();
            let length: f64 = block.iter().map(|(_, m, _)| dist(m.from, m.to)).sum();
            assert!((length / minutes - 600.0).abs() < 0.1, "line {line}: {} mm/min", length / minutes);
        }
    }
}

#[test]
fn g93_states_the_time_of_its_own_block() {
    // 30 mm in 1/10 of a minute, then 10 mm in 1/10 with the part held at A90.
    let p = ok("G21 G90\nG0 X0 Y0 Z20.\nG93 G1 X30. F10.\nG0 A90.\nG1 X40. F10.\nG94\nG1 X50. F70.\n");
    let feed = |line| moves_of(&p, line)[0].0.feed.expect("a feed");
    assert!((feed(3) - 300.0).abs() < 1e-9 && (feed(5) - 100.0).abs() < 1e-9, "{} {}", feed(3), feed(5));
    assert_eq!(feed(7), 70.0);
    // An inch program: 1 inch in half a minute.
    let p = ok("G20 G90\nG0 X0 Y0 Z1.\nG93 G1 X1. F2.\n");
    assert!((moves_of(&p, 3)[0].0.feed.expect("a feed") - 50.8).abs() < 1e-9);
    // A turn with the tool on the A axis moves no point of the part: no speed, and no refusal.
    let p = ok("G21 G90\nG0 X0 Y0 Z0\nG93 G1 A90. F2.\n");
    assert!(moves_of(&p, 3).iter().all(|(m, _)| m.feed.is_none()));
}

#[test]
fn what_is_not_read_is_refused_by_its_line() {
    let head = "G21 G90 G0 X0 Y0 Z20.\n";
    for (blocks, line, word) in [
        ("G93 G1 X10. F2.\nG1 X20.\n", 3, "G93"),
        ("G93 G1 X10. F2.\nG94\nG1 X20.\n", 4, "feed"),
        ("G1 X10. F200.\nG93\nG1 X20.\n", 4, "G93"),
        ("G1 X10. F200.\nG93 G1 X20. F2.\nG94\nG1 X30.\n", 5, "feed"),
        ("G93\nG2 X10. I5. J0 F2.\n", 3, "G93"),
        ("G93\nG81 X10. Z-3. R2. F2.\n", 3, "G93"),
        ("G93\nG53 G1 X10. F2.\n", 3, "G93"),
        ("G1 X10. A5.\n", 2, "feed"),
        ("G2 X10. I5. J0 A5. F200.\n", 2, "A5"),
        ("G2 X10. I5. J0 F200.\nA5.\n", 3, "A5"),
        ("G81 X10. Z-3. R2. F200.\nA5.\n", 3, "A5"),
        ("G0 A5.\nG2 X10. I5. J0 F200.\n", 3, "A5"),
        ("G0 A5.\nG81 X10. Z-3. R2. F200.\n", 3, "A5"),
        ("G53 G0 Z0 A5.\n", 2, "A5"),
        ("T2 M6 A5.\n", 2, "A5"),
        ("G0 X1. A5. P2.\n", 2, "A5"),
        ("G0 X1. A2000000.\n", 2, "2000000"),
        ("G0 X1. A900000.\n", 2, "short lines"),
        ("G0 X1. B5.\n", 2, "B5"),
    ] {
        let e = refused(&format!("{head}{blocks}"));
        assert!(e.line() == line && format!("{e}").contains(word), "{blocks:?}: want line {line} and {word:?}, got {e}");
    }
}

#[test]
fn compensation_does_not_run_while_the_part_turns_or_under_g93() {
    let mut o = turning(false);
    o.cutter_radii.d_registers = vec![(1, 3.0)];
    let read = |blocks: &str| parse_in_time(&format!("G21 G90 G17 G0 X-10. Y0 Z20.\n{blocks}"), &o);
    // The contour alone is read at A0, so each refusal below is of the word it adds.
    read("G41 D1 G1 X0 F200.\nG1 X20.\nG40 G1 X30.\nG1 X40. A5.\n").expect("compensation at A0, then a turn");
    for (blocks, line, word) in [
        ("G41 D1 G1 X0 F200.\nG1 X20. A5.\nG40 G1 X30.\n", 3, "compensation"),
        ("G93 G41 D1 G1 X0 F2.\nG1 X20. F2.\nG40 G1 X30. F2.\n", 2, "G93"),
        ("G0 A5.\nG41 D1 G1 X0 A0 F200.\nG1 X20.\nG40 G1 X30.\n", 3, "beside a cutter compensation code"),
    ] {
        let e = read(blocks).expect_err(blocks);
        assert!(e.line() == line && format!("{e}").contains(word), "{blocks:?}: want line {line} and {word:?}, got {e}");
    }
}

#[test]
fn the_option_opens_only_what_it_names() {
    // Without it: the refusals of an indexed axis, and of three axes, as before.
    let indexed = ParseOptions { continuous_a: false, ..turning(false) };
    let nc = "G21 G90 G0 X0 Y0 Z20.\nG1 X10. A5. F200.\n";
    assert!(matches!(parse_in_time(nc, &indexed), Err(GcodeError::UnsupportedCode { line: 2, .. })));
    let g93 = "G21 G90 G0 X0 Y0 Z20.\nG93 G1 X10. F2.\n";
    assert!(matches!(parse_in_time(g93, &indexed), Err(GcodeError::UnsupportedCode { line: 2, .. })));
    let p = parse_in_time("G21 G90 G0 X0 Y0 Z20.\nG0 A5.\nG0 X1.\n", &indexed).expect("an index");
    assert!(p.sections.iter().all(|s| s.a_angles.is_empty()) && p.index_turns.len() == 1);
    // It needs the sense of the axis.
    let e = parse_in_time(nc, &ParseOptions { indexed_a: None, ..turning(false) });
    assert!(matches!(&e, Err(GcodeError::InvalidOptions { field, .. }) if field == "continuous_a"), "{e:?}");
    // A 3-axis program is the same with it and without it, but for the angles.
    let nc = "G21 G90 G54\nT1 M6\nS900 M3\nG0 X0 Y0 Z5.\nG1 Z-1. F100.\nG3 X10. I5. J0\nG83 X20. Z-9. R2. Q3. F80.\nG80\nM30\n";
    let (a, b) = (ok(nc), parse_in_time(nc, &indexed).expect("read"));
    assert_eq!(a.sections.len(), b.sections.len());
    for (a, b) in a.sections.iter().zip(&b.sections) {
        assert_eq!((&a.toolpath.moves, &a.move_lines), (&b.toolpath.moves, &b.move_lines));
        assert_eq!(a.a_angles.len(), a.toolpath.moves.len());
    }
}

#[test]
fn a_turn_keeps_the_kind_of_z_that_the_program_gave() {
    // Work Z150 is machine Z0. The marks of #9060 are on the short lines of a turn too.
    let nc = "G21 G90 G54\nG0 X0. Y0. Z20.\nG53 G0 Z0.\nG1 A3. F200.\nG0 Z150.\nG53 G0 Z0.\nG1 A0. Z10.\nG0 X6.\n";
    let p = parse_in_time(nc, &ParseOptions { keep_nose_moves: true, ..turning(false) }).expect("read");
    let [s] = &p.sections[..] else { panic!("one section: {}", p.sections.len()) };
    assert_eq!((s.machine_z.len(), s.a_angles.len()), (s.toolpath.moves.len(), s.toolpath.moves.len()));
    let of = |line: usize| -> Vec<[bool; 2]> { s.move_lines.iter().zip(&s.machine_z).filter(|(l, _)| **l == line).map(|(_, z)| *z).collect() };
    assert!(of(4).len() > 1 && of(4).iter().all(|z| *z == [true, true]), "A alone leaves the slide there: {:?}", of(4));
    assert_eq!((of(5), of(6)), (vec![[true, false]], vec![[false, true]]), "the same number is another place");
    let down = of(7);
    assert!(down[0] == [true, false] && down[1..].iter().all(|z| *z == [false, false]), "a Z word ends it: {down:?}");
    assert_eq!(of(8), [[false, false]]);
    // The slide moves with the axis that A holds, not with the axis of the last short line.
    assert!(moves_of(&p, 5).iter().chain(&moves_of(&p, 6)).all(|(m, a)| (lean(m).abs() - 3.0).abs() < 1e-9 && a.to_deg == 3.0));
}