//! The A B trunnion (a VF with a Haas TR table: A tilts the cradle about X
//! and carries B, the platter, about the cradle's Z). The Haas post indexes
//! it 3+2 from each setup's part turn (#326 alignment): the stream states
//! the turn (`PARAM PartTurn`, `PARAM PartShift`), the post finds the one
//! A and B whose table turn is that rotation, lifts Z to the machine's safe
//! Z, turns both on one line (M11 M13 before, M10 M12 after with
//! rotaryBrake), and posts X Y Z unchanged: the one work offset sits on the
//! A B pivot. It refuses by name a turned setup until the post option
//! trunnionSetups says what it is, a turn the trunnion cannot make, an A
//! past travel, a work offset off the pivot, and a tilted move.
//!
//! Provenance: our own tests over a made-up machine (round numbers, no
//! real machine's data). The brake codes: Haas Mill Operator's Manual
//! 96-8000 rev V, M10-M13. The rotation algebra is plain rigid-body math,
//! written here by hand so the post is checked against an independent
//! rotation, not against itself. The app's own stream for it is in
//! `haas_trunnion_ab_app.rs`.

use camcraft_app::cl::MoveKind;
use camcraft_app::machine::parse_mch;
use camcraft_app::post::{cnc, engine, machine};
use serde_json::{Value, json};
use std::path::Path;

/// A made-up table-table trunnion on a made-up mill: A about +X (travel
/// -120..120) carrying B about +Z (continuous). `{SIGN}` is the sign
/// convention both rotaries state.
const TRUNNION: &str = r#"{
  "general": { "model": "EXAMPLE A B TRUNNION MILL", "vendor": "test", "kind": "mill" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 0.0 }, "safe_retract": 0.0, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
            { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
          ] }
        ] },
        { "id": "cradle", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "sign_convention": "{SIGN}",
          "travel": { "min": -120.0, "max": 120.0 }, "parts": [
          { "id": "platter", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0], "sign_convention": "{SIGN}" }
        ] },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "max_speed": 15000.0, "rigid_tapping": true },
          "tool_station": { "coolants": [ { "name": "Flood", "mCode": "M8" } ] } }
      ] }
    ] } },
  "controller": { "post": "Haas" }
}"#;

pub(crate) fn mch(sign: &str) -> Value {
    let m = parse_mch(&TRUNNION.replace("{SIGN}", sign)).unwrap_or_else(|e| panic!("the example trunnion parses: {e}"));
    machine::mirror(&m)
}

fn haas() -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/haas.cps");
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

pub(crate) fn post(m: &Value, stream: &str, opts: Value) -> engine::PostOutput {
    engine::run_with(&haas(), m, stream, &opts).unwrap_or_else(|e| panic!("the engine runs: {e}"))
}

type M3 = [[f64; 3]; 3];

pub(crate) fn rx(deg: f64) -> M3 {
    let (s, c) = deg.to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
fn ry(deg: f64) -> M3 {
    let (s, c) = deg.to_radians().sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn rz(deg: f64) -> M3 {
    let (s, c) = deg.to_radians().sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}
fn mul(a: M3, b: M3) -> M3 {
    let mut o = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}
fn apply(r: M3, p: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| r[i][0] * p[0] + r[i][1] * p[1] + r[i][2] * p[2])
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The A B pivot in the document frame (the part as clamped at A0 B0).
const PIVOT: [f64; 3] = [10.0, 20.0, -30.0];

/// One setup: its part turn and translation (document to setup frame).
#[derive(Clone, Copy)]
struct Setup {
    turn: M3,
    shift: [f64; 3],
}

const UPRIGHT: Setup = Setup { turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], shift: [0.0; 3] };

fn turned(turn: M3) -> Setup {
    Setup { turn, shift: [5.0, -7.0, 2.0] }
}

/// Where the setup frame has the pivot: its work offset's origin.
fn origin(s: Setup) -> [f64; 3] {
    add(apply(s.turn, PIVOT), s.shift)
}

/// The square, in the document frame about the pivot (the part's own
/// points, as clamped), so each section cuts the same metal.
fn square_doc() -> Vec<(MoveKind, [f64; 3], Option<f64>)> {
    let q = |x: f64, y: f64, z: f64| add(PIVOT, [x, y, z]);
    vec![
        (MoveKind::Rapid, q(0.0, -10.0, 60.0), None),
        (MoveKind::Rapid, q(0.0, -10.0, 45.0), None),
        (MoveKind::Plunge, q(0.0, -10.0, 40.0), Some(200.0)),
        (MoveKind::Feed, q(30.0, -10.0, 40.0), Some(600.0)),
        (MoveKind::Feed, q(30.0, 10.0, 40.0), Some(600.0)),
        (MoveKind::Rapid, q(30.0, 10.0, 60.0), None),
    ]
}

fn mv(kind: MoveKind, p: [f64; 3], feed: Option<f64>, abc: Option<[f64; 3]>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x: p[0],
        y: p[1],
        z: p[2],
        feed,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc,
    })
}

fn words(v: &[f64]) -> String {
    v.iter().map(|x| format!("{x:.9}")).collect::<Vec<_>>().join(" ")
}

/// One operation as `post::dump` writes it: its parameters (the part turn
/// only for a turned setup), its tool, the section, its moves in the setup
/// frame. `nudge` moves its work offset off the pivot's image.
fn section(recs: &mut Vec<cnc::Record>, name: &str, s: Setup, nudge: [f64; 3], abc: Option<[f64; 3]>) {
    let o = add(origin(s), nudge);
    let p = |n: &str, v: Value| cnc::Record::Param { name: n.into(), value: v };
    recs.push(p("OperationName", json!(name)));
    recs.push(p("SpindleSpeed", json!(6000)));
    recs.push(p("ClearancePlane", json!(60.0)));
    recs.push(p("WorkOffset", json!("G54")));
    recs.push(p("OriginX", json!(o[0])));
    recs.push(p("OriginY", json!(o[1])));
    recs.push(p("OriginZ", json!(o[2])));
    let r = s.turn;
    if r != UPRIGHT.turn || s.shift != [0.0; 3] {
        recs.push(p("PartTurn", json!(words(&[r[0], r[1], r[2]].concat()))));
        recs.push(p("PartShift", json!(words(&s.shift))));
    }
    recs.push(cnc::Record::Tool { number: 3, name: "10MM END MILL".into() });
    recs.push(cnc::Record::Section { begin: true });
    for (k, q, f) in square_doc() {
        recs.push(mv(k, add(apply(s.turn, q), s.shift), f, abc));
    }
    recs.push(cnc::Record::Section { begin: false });
}

fn stream(setups: &[Setup]) -> String {
    let mut recs = Vec::new();
    for (i, s) in setups.iter().enumerate() {
        section(&mut recs, &format!("OP{}", i + 1), *s, [0.0; 3], None);
    }
    cnc::serialize(&recs)
}

pub(crate) fn index_opts(mode: &str) -> Value {
    json!({ "Units": "mm", "rotaryBrake": true, "trunnionSetups": mode })
}

fn refused(out: &engine::PostOutput, why: &str) {
    assert!(out.warnings.iter().any(|w| w.contains(why)), "must refuse by name ({why}), got {:?}\n{}", out.warnings, out.program);
}

fn word(t: &str) -> Option<(char, f64)> {
    let mut c = t.chars();
    let l = c.next()?;
    let n: f64 = c.as_str().parse().ok()?;
    Some((l, n))
}

/// The lines that turn the table (comments and the header aside).
pub(crate) fn ab_lines(nc: &str) -> Vec<(usize, String)> {
    nc.lines()
        .enumerate()
        .filter(|(_, l)| !l.contains('(') && l.split(' ').any(|t| matches!(word(t), Some(('A' | 'B', _)))))
        .map(|(i, l)| (i, l.to_owned()))
        .collect()
}

/// The table turns to the part turn of each setup, on one line, with Z up
/// and both brakes released around it; X Y come first after the turn; the
/// program ends with the table back at A0 B0.
#[test]
fn each_setup_indexes_a_and_b_from_its_part_turn() {
    let side = turned(mul(rx(30.0), rz(90.0)));
    let out = post(&mch("table_rh"), &stream(&[UPRIGHT, side]), index_opts("index"));
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    let nc = out.program;
    let lines: Vec<&str> = nc.lines().collect();
    let ab = ab_lines(&nc);
    let got: Vec<&str> = ab.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(got, ["G0 A0. B0.", "G0 A30. B90.", "G0 A0. B0."], "{nc}");
    for (i, _) in &ab[..2] {
        let i = *i;
        assert_eq!(&lines[i - 3..=i + 2], ["G53 G0 Z0.", "M11", "M13", lines[i], "M10", "M12"], "{nc}");
        assert!(lines[i + 3].starts_with("G0 X") && !lines[i + 3].contains('Z'), "X Y first after the turn\n{nc}");
    }
    assert_eq!(nc.matches("(A B TRUNNION - G54 ON THE A B PIVOT, SET AT A0 B0)").count(), 1, "{nc}");
    // X Y Z post unchanged: each feed reaches, relative to the pivot, the
    // part's own point turned by the table's turn.
    let r = mul(rx(30.0), rz(90.0));
    let want: Vec<[f64; 3]> = [[0.0, -10.0, 40.0], [30.0, -10.0, 40.0], [30.0, 10.0, 40.0]].iter().map(|q| apply(r, *q)).collect();
    let mut got = Vec::new();
    let mut last = [f64::NAN; 3];
    for l in &lines[ab[1].0..ab[2].0] {
        for t in l.split(' ') {
            match word(t) {
                Some(('X', v)) => last[0] = v,
                Some(('Y', v)) => last[1] = v,
                Some(('Z', v)) => last[2] = v,
                _ => {}
            }
        }
        if l.starts_with("G1 ") {
            got.push(last);
        }
    }
    assert_eq!(got.len(), want.len(), "{nc}");
    for (g, w) in got.iter().zip(&want) {
        for k in 0..3 {
            assert!((g[k] - w[k]).abs() < 0.0015, "{g:?} for {w:?}\n{nc}");
        }
    }
}

/// tool_rh turns the other way for the same part turn.
#[test]
fn the_words_follow_the_sign_convention() {
    let side = turned(mul(rx(30.0), rz(90.0)));
    let out = post(&mch("tool_rh"), &stream(&[side]), index_opts("index"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let got: Vec<String> = ab_lines(&out.program).into_iter().map(|(_, l)| l).collect();
    assert_eq!(got, ["G0 A-30. B-90.", "G0 A0. B0."], "{}", out.program);
}

/// Clamped that way: the table stays at A0 B0 for every setup.
#[test]
fn clamped_setups_hold_the_table_at_a0_b0() {
    let side = turned(mul(rx(30.0), rz(90.0)));
    let out = post(&mch("table_rh"), &stream(&[UPRIGHT, side]), index_opts("clamp"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let got: Vec<String> = ab_lines(&out.program).into_iter().map(|(_, l)| l).collect();
    assert_eq!(got, ["G0 A0. B0.", "G0 A0. B0."], "{}", out.program);
}

#[test]
fn a_turned_setup_is_refused_until_the_option_says_what_it_is() {
    let side = turned(rx(30.0));
    let out = post(&mch("table_rh"), &stream(&[side]), json!({ "Units": "mm" }));
    refused(&out, "set the post option trunnionSetups");
    // An upright job needs no option.
    let out = post(&mch("table_rh"), &stream(&[UPRIGHT]), json!({ "Units": "mm" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn a_turn_the_trunnion_cannot_make_is_refused() {
    let out = post(&mch("table_rh"), &stream(&[turned(ry(30.0))]), index_opts("index"));
    refused(&out, "the A tilt and the B platter cannot make this turn");
}

/// Every turn the trunnion makes posts, whatever its angles. The part turn
/// reaches the post as 9-decimal words, so the turn read back from A and B
/// misses them by the rounding alone (about 1e-8 degrees); read as acos of
/// the trace, that rounding came out at up to 0.002 degrees and refused
/// about a third of these turns past the 0.001 the post allows.
#[test]
fn every_turn_the_trunnion_makes_posts_from_its_rounded_words() {
    let mut setups = Vec::new();
    for i in -109..110 {
        for b in [0.0, 90.0, -45.0, 137.0] {
            setups.push(turned(mul(rx(f64::from(i) + 0.2867), rz(b))));
        }
    }
    let out = post(&mch("table_rh"), &stream(&setups), index_opts("index"));
    assert!(out.warnings.is_empty(), "{} refused, the first: {:?}", out.warnings.len(), out.warnings.first());
}

/// The allowance still bites: a turn tipped about Y, which the A tilt and
/// the B platter cannot make, is refused past 0.001 degrees and posts under.
#[test]
fn a_turn_a_little_off_the_trunnion_is_refused_past_the_allowance() {
    let off = |deg: f64| turned(mul(ry(deg), mul(rx(30.0), rz(90.0))));
    let out = post(&mch("table_rh"), &stream(&[off(0.003)]), index_opts("index"));
    refused(&out, "the A tilt and the B platter cannot make this turn");
    let out = post(&mch("table_rh"), &stream(&[off(0.0005)]), index_opts("index"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn an_a_past_travel_is_refused() {
    let out = post(&mch("table_rh"), &stream(&[turned(rx(150.0))]), index_opts("index"));
    refused(&out, "past the A travel -120 to 120 degrees");
    // The same tilt the other way round is inside it.
    let out = post(&mch("table_rh"), &stream(&[turned(rx(-110.0))]), index_opts("index"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn a_work_offset_off_the_pivot_is_refused() {
    let mut recs = Vec::new();
    section(&mut recs, "OP1", UPRIGHT, [0.0; 3], None);
    section(&mut recs, "OP2", turned(rx(30.0)), [0.5, 0.0, 0.0], None);
    let out = post(&mch("table_rh"), &cnc::serialize(&recs), index_opts("index"));
    refused(&out, "work offset G54 in operation OP2 stands 0.5 from where it stood in operation OP1");
}

#[test]
fn a_tilted_move_is_refused_on_the_trunnion() {
    let mut recs = Vec::new();
    section(&mut recs, "OP1", UPRIGHT, [0.0; 3], Some([30.0, 0.0, 0.0]));
    // Thrown, not dropped with a warning: every move of the section is
    // tilted, so a warning would leave a program with no motion.
    let err = engine::run_with(&haas(), &mch("table_rh"), &cnc::serialize(&recs), &index_opts("index")).expect_err("refused");
    assert!(err.to_string().contains("turns the part by its setup's part turn on the A B trunnion"), "{err}");
}
