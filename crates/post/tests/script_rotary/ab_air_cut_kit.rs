//! #5315: the air-cut tester kit for a classic Haas control with a TR210
//! A/B trunnion (`docs/tester-kits/haas-classic-tr210-airtest/`). The kit's
//! program holds the spindle's end at a fixed gap above a reference ball
//! on the table while A and B turn, so the operator sees whether the
//! machine tracks the ball before anything cuts.
//!
//! The test builds the stream from the kit's numbers, posts it with the
//! Haas post and the kit's machine file, and checks the posted words with
//! its own forward model (the one the reporter used to make a program that
//! ran on a real machine): the tool tip stands the standoff straight above
//! the top of the ball (its centre plus the radius, at every tilt) at every
//! block end and at the middle of every block, where the control moves the
//! five axes in a straight line in their space. A second check measures the
//! true clearance from the whole tool end (a flat face up to `NOSE_RADIUS`)
//! to the whole sphere, at the block ends and at points along each block.
//! The program is compared with its golden file.
//!
//! Directions of +A and +B and the A-axis height are UNPROVEN on the real
//! machine (kit README): they are the constants at the top, at the values
//! of the reporter's account and the drawing, and the golden changes with
//! them.
//!
//! Provenance: our own stream over the machine numbers that the reporter
//! of #5315 measured with a spindle probe (issue comments) and the Haas
//! Mill Operator's Manual 96-8000 rev V (G93, M10-M13); rigid-body math by
//! hand.
//!
//! Regenerate the golden after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_rotary ab_air_cut_kit::`
//!
//! Gate map: covers haas.cps (airTest, solvedMove, g93), post::trunnion_ik,
//! post::trunnion_config, post::engine.

use camcraft_post::cl::axis_to_angles;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::json;
use std::path::{Path, PathBuf};

// UNPROVEN on the real machine (README): the A axis height above the
// platter face (the drawing's 3.2; the catalogue says 3.0, not measured),
// and the turn of +A (the platter's top tilts toward the operator) and +B
// (the platter turns clockwise seen from above), from the reporter's words.
const A_HEIGHT: f64 = 3.2;
/// The top of the 12.695 reference ball at A0 B0, in G54 (platter face centre).
const BALL_TOP: [f64; 3] = [-55.428, -23.555, 81.430];
/// The reference ball's radius, mm.
const BALL_RADIUS: f64 = 12.695 / 2.0;
/// The ball's centre at A0 B0: the probed top less the radius. The program
/// tracks the centre: the point that is the top at A0 B0 is on the ball's
/// side when A tilts, and a gap held above it is no gap to the sphere.
const BALL_CENTRE: [f64; 3] = [BALL_TOP[0], BALL_TOP[1], BALL_TOP[2] - BALL_RADIUS];
/// The gap that the operator wants between the stylus (or the bare nose)
/// and the ball, mm.
const STANDOFF: f64 = 0.5;
/// How far anything below the spindle's gauge line reaches (a probe's
/// length), mm. The post's airTest writes no G43 and cancels G49, so the Z
/// word is the gauge line: 0 is a bare spindle. With a probe in the spindle
/// give its length here, or the stylus stands that far below the standoff.
const BELOW_GAUGE_LINE: f64 = 0.0;
/// The tool end as the kit assumes it: a flat face square to the spindle at
/// the Z word (less `BELOW_GAUGE_LINE`), of this radius at most, mm. The
/// clearance check holds for any flat end up to this radius and for a point.
const NOSE_RADIUS: f64 = 50.0;
/// The least clearance between the tool end and the ball (README): the
/// standoff less the 0.003 mm of the words at a block end, and less 0.01 mm
/// along a block.
const MIN_CLEARANCE_END: f64 = STANDOFF - 0.003;
const MIN_CLEARANCE_ALONG: f64 = STANDOFF - 0.01;
/// Largest turn of A or B in one block, degrees.
const STEP: f64 = 1.0;

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

type M3 = [[f64; 3]; 3];

fn rx(deg: f64) -> M3 {
    let (s, c) = deg.to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn rz(deg: f64) -> M3 {
    let (s, c) = deg.to_radians().sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn apply(m: M3, p: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2])
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Where the ball's centre stands in G54 with the table at (`a`, `b`): B
/// turns about the platter axis, A about the cradle line (Y 0, Z `A_HEIGHT`).
fn centre_at(a: f64, b: f64) -> [f64; 3] {
    let pivot = [0.0, 0.0, A_HEIGHT];
    add(pivot, apply(rx(a), sub(apply(rz(-b), BALL_CENTRE), pivot)))
}

/// The tool axis in the part's frame that stands up when the table is at
/// (`a`, `b`).
fn axis_at(a: f64, b: f64) -> [f64; 3] {
    apply(rz(b), apply(rx(-a), [0.0, 0.0, 1.0]))
}

/// The table's (A, B) at each block end, from the first pose: A to the
/// start of the sweep at B0; B once round from 1 to 359 while A follows
/// 75 + 15 y / r (y: the ball's Y at that B, r: its distance from the B
/// axis); then A and B back to zero together.
fn path() -> Vec<(f64, f64)> {
    let r = BALL_TOP[0].hypot(BALL_TOP[1]);
    let a_at = |b: f64| 75.0 + 15.0 * apply(rz(-b), BALL_TOP)[1] / r;
    let mut out = Vec::new();
    let a0 = a_at(0.0);
    let n1 = (a0 / STEP).ceil() as usize;
    out.extend((1..=n1).map(|i| (a0 * i as f64 / n1 as f64, 0.0)));
    out.extend((1..=359).map(|k| (a_at(f64::from(k)), f64::from(k))));
    let (a_end, b_end) = (a_at(359.0), 359.0);
    let n3 = (a_end.max(360.0 - b_end) / STEP).ceil() as usize;
    out.extend((1..=n3).map(|i| {
        let t = i as f64 / n3 as f64;
        (a_end * (1.0 - t), b_end + (360.0 - b_end) * t)
    }));
    out
}

fn word(p: [f64; 3], abc: [f64; 3]) -> String {
    let m = |v: f64| (v * 1000.0).round() as i64;
    format!("X {} Y {} Z {} A {} B {} C {}", m(p[0]), m(p[1]), m(p[2]), m(abc[0]), m(abc[1]), m(abc[2]))
}

/// The stream: the tool tip in the part's frame (the ball's centre, and the
/// radius and the standoff along the tool axis), the tool axis as angles.
fn stream() -> String {
    let pose = |a: f64, b: f64| {
        let n = axis_at(a, b);
        let tip = add(BALL_CENTRE, n.map(|v| v * (BALL_RADIUS + STANDOFF + BELOW_GAUGE_LINE)));
        word(tip, axis_to_angles(n))
    };
    let mut s = String::from("; HSMW-CNC v1\nPARAM WorkOffset 1\nPARAM OperationName AIRCUT\nPARAM SectionMode simultaneous 5-axis\nSECTION AIR\n");
    s.push_str(&format!("Rapid {}\n", pose(0.0, 0.0)));
    for (a, b) in path() {
        s.push_str(&format!("Feed {} F 500000\n", pose(a, b)));
    }
    s.push_str("ENDSECTION\n");
    s
}

fn post() -> engine::PostOutput {
    let text = std::fs::read_to_string(repo("docs/tester-kits/haas-classic-tr210-airtest/haas-vf5-tr210-classic.mch"))
        .unwrap_or_else(|e| panic!("kit machine: {e}"));
    let m = machine::mirror(&parse_mch(&text).unwrap_or_else(|e| panic!("kit machine parses: {e}")));
    let haas = std::fs::read_to_string(repo("assets/posts/haas.cps")).expect("haas.cps");
    engine::run_with(&haas, &m, &stream(), &json!({ "Units": "mm", "airTest": true, "rotaryBrake": true }))
        .unwrap_or_else(|e| panic!("the kit posts: {e}"))
}

/// The G1 blocks that carry X Y Z A B: [x, y, z, a, b].
fn poses(program: &str) -> Vec<[f64; 5]> {
    let val = |ws: &[&str], c: char| -> Option<f64> {
        ws.iter().find(|w| w.starts_with(c)).and_then(|w| w[1..].parse().ok())
    };
    program
        .lines()
        .map(|l| l.split('(').next().unwrap_or("").split_whitespace().collect::<Vec<_>>())
        .filter(|ws| ws.iter().any(|w| *w == "G1" || *w == "G0"))
        .filter_map(|ws| Some([val(&ws, 'X')?, val(&ws, 'Y')?, val(&ws, 'Z')?, val(&ws, 'A')?, val(&ws, 'B')?]))
        .collect()
}

/// The tool tip that the kit wants with the table at (`a`, `b`): straight
/// above the ball's centre by the radius and the standoff.
fn want_at(a: f64, b: f64) -> [f64; 3] {
    add(centre_at(a, b), [0.0, 0.0, BALL_RADIUS + STANDOFF + BELOW_GAUGE_LINE])
}

/// How far the tool tip stands from the point that the kit wants.
fn miss(p: [f64; 5]) -> f64 {
    sub([p[0], p[1], p[2]], want_at(p[3], p[4])).iter().map(|d| d * d).sum::<f64>().sqrt()
}

/// The true clearance from the tool end (a flat face square to Z, of radius
/// `rho`, `BELOW_GAUGE_LINE` under the Z word) to the whole sphere. At or
/// below the centre's height the face is in the ball or beside it, which the
/// kit never allows: the value is then negative.
fn clearance(p: [f64; 5], rho: f64) -> f64 {
    let c = centre_at(p[3], p[4]);
    let dz = p[2] - BELOW_GAUGE_LINE - c[2];
    if dz <= 0.0 {
        return dz - BALL_RADIUS;
    }
    let d = (p[0] - c[0]).hypot(p[1] - c[1]);
    // The point of the face nearest the centre: straight above it when the
    // face reaches over the centre, else on the face's rim.
    (d - rho).max(0.0).hypot(dz) - BALL_RADIUS
}

/// The least clearance at the block ends and along the blocks (15 points
/// inside each block, the five axes in a straight line), the least of a
/// point end and a flat end of `NOSE_RADIUS`.
fn least_clearance(p: &[[f64; 5]]) -> (f64, f64) {
    let both = |q: [f64; 5]| clearance(q, 0.0).min(clearance(q, NOSE_RADIUS));
    let ends = p.iter().map(|q| both(*q)).fold(f64::INFINITY, f64::min);
    let mut along = f64::INFINITY;
    for w in p.windows(2) {
        for k in 1..16 {
            let t = f64::from(k) / 16.0;
            along = along.min(both([0, 1, 2, 3, 4].map(|i| w[0][i] + (w[1][i] - w[0][i]) * t)));
        }
    }
    (ends, along)
}

#[test]
fn the_kit_holds_the_standoff_at_each_block_end_and_in_each_block() {
    let out = post();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let p = poses(&out.program);
    assert!(p.len() >= path().len(), "{} poses for {} path points", p.len(), path().len());
    // The words are written to 0.001 mm and 0.001 degree.
    let ends = p.iter().map(|q| miss(*q)).fold(0.0, f64::max);
    assert!(ends < 0.003, "a block end is {ends} mm off the standoff");
    // The control moves X Y Z A B in a straight line in their own space.
    let mut mid = 0.0f64;
    for w in p.windows(2) {
        let h = [0, 1, 2, 3, 4].map(|k| 0.5 * (w[0][k] + w[1][k]));
        mid = mid.max(miss(h));
    }
    assert!(mid < 0.01, "a block middle is {mid} mm off the standoff");
}

#[test]
fn the_tool_end_clears_the_whole_ball_by_the_standoff() {
    let p = poses(&post().program);
    let (ends, along) = least_clearance(&p);
    assert!(ends >= MIN_CLEARANCE_END, "a block end clears the ball by {ends} mm");
    assert!(along >= MIN_CLEARANCE_ALONG, "a block clears the ball by {along} mm");
}

#[test]
fn the_clearance_check_fails_a_gap_held_over_the_top_point() {
    // The first program of this kit held the gap over the point that is the
    // ball's top at A0 B0; at A near 90 that point is on the ball's side and
    // the gauge line passed 0.019 mm from the sphere. The check sees it.
    let first: Vec<[f64; 5]> = [(0.0, 0.0), (45.0, 30.0), (89.0, 90.0)]
        .iter()
        .map(|&(a, b)| {
            let top = add(centre_at(a, b), apply(rx(a), apply(rz(-b), [0.0, 0.0, BALL_RADIUS])));
            [top[0], top[1], top[2] + STANDOFF + BELOW_GAUGE_LINE, a, b]
        })
        .collect();
    assert!(clearance(first[0], 0.0) > MIN_CLEARANCE_END, "at A0 B0 the old gap was right");
    let (ends, _) = least_clearance(&first);
    assert!(ends < 0.1, "the old program reads as {ends} mm clear");
}

#[test]
fn no_block_turns_a_or_b_by_more_than_the_step_and_g93_is_left() {
    let out = post();
    let p = poses(&out.program);
    for w in p.windows(2) {
        let (da, db) = ((w[1][3] - w[0][3]).abs(), (w[1][4] - w[0][4]).abs());
        assert!(da <= STEP + 2e-3 && db <= STEP + 2e-3, "a block turns A {da} and B {db}");
    }
    let lines: Vec<&str> = out.program.lines().collect();
    let last_g1 = lines.iter().rposition(|l| l.contains("G1")).expect("a G1");
    let g94 = lines.iter().rposition(|l| l.split_whitespace().any(|w| w == "G94")).expect("G94");
    assert!(g94 > last_g1, "G93 is left on:\n{}", out.program);
}

#[test]
fn the_kit_program_matches_its_golden() {
    let out = post();
    let path = repo("docs/tester-kits/haas-classic-tr210-airtest/air_cut_tr210.nc");
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&path, &out.program).expect("write golden");
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(out.program, want);
}

#[test]
fn the_check_sees_a_wrong_direction_of_a_or_b() {
    // The same words, read with +A or +B turned the other way, miss by
    // millimetres: the standoff check is not blind to the unproven signs.
    let p = poses(&post().program);
    let tilted = p.iter().find(|q| q[3] > 60.0 && q[4] > 20.0).expect("a tilted pose");
    assert!(miss(*tilted) < 0.003);
    let wrong = |a: f64, b: f64| {
        let want = want_at(a, b);
        sub([tilted[0], tilted[1], tilted[2]], want).iter().map(|d| d * d).sum::<f64>().sqrt()
    };
    assert!(wrong(-tilted[3], tilted[4]) > 5.0, "a reversed A reads as {} mm", wrong(-tilted[3], tilted[4]));
    assert!(wrong(tilted[3], -tilted[4]) > 5.0, "a reversed B reads as {} mm", wrong(tilted[3], -tilted[4]));
}
