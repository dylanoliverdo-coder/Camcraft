//! #6743: the LinuxCNC post writes an A word (a 4th axis, A about X) for a
//! machine file that states one: indexed (Z up, G0 A, then the turned
//! frame) and simultaneous (A counted on through 360 with no rollover,
//! G93 inverse time on a move that turns A and moves X Y Z, F in degrees
//! per minute on an A-only turn, A unwound to -180..180 at the next
//! section's index). A machine with no A about X keeps the 3-axis
//! refusal, and B and C words stay refused by name.
//!
//! Provenance: original record streams over our own machine files and
//! post; the LinuxCNC G-code reference (linuxcnc.org/docs, 2.9: G93 /
//! G94 feed rate modes, the feed of a move with rotary axes) and INI
//! reference ([AXIS_A] WRAPPED_ROTARY, MIN_LIMIT / MAX_LIMIT) for the
//! behaviour pinned here. No vendor material.
//!
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_rotary linuxcnc_rotary_a::`
//!
//! Gate map (M4.4): covers assets/posts/linuxcnc.cps,
//! assets/machines/linuxcnc-4axis.mch, camcraft_post::post::engine,
//! camcraft_post::post::machine.

mod refusals; // one pin per named 4th-axis refusal

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{cnc, engine, machine};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const POST: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const FOUR: &str = include_str!("../../../../assets/machines/linuxcnc-4axis.mch");
const THREE: &str = include_str!("../../../../assets/machines/linuxcnc-3axis.mch");

fn mirrored(text: &str) -> Value {
    machine::mirror(&parse_mch(text).expect("the machine file parses"))
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, abc: Option<[f64; 3]>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind,
        x,
        y,
        z,
        feed: (kind != MoveKind::Rapid).then_some(600.0),
        center: None,
        ccw: false,
        plane: Default::default(),
        abc,
    })
}

/// The tip on a cylinder of radius `r` about X, under a tool standing at
/// tool angle `a` (the tool axis (0, -sin a, cos a)).
fn on(kind: MoveKind, x: f64, r: f64, a: f64) -> cnc::Record {
    let t = a.to_radians();
    mv(kind, x, -r * t.sin(), r * t.cos(), Some([a, 0.0, 0.0]))
}

fn section(name: &str, moves: Vec<cnc::Record>) -> Vec<cnc::Record> {
    let mut records = vec![
        cnc::Record::Param { name: "OperationName".into(), value: json!(name) },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(6000) },
        cnc::Record::Param { name: "ClearancePlane".into(), value: json!(40.0) },
        cnc::Record::Param { name: "RetractPlane".into(), value: json!(20.0) },
        cnc::Record::Param { name: "WorkOffset".into(), value: json!(1) },
        cnc::Record::Tool { number: 3, name: "BALL 6".into() },
        cnc::Record::Section { begin: true },
    ];
    records.extend(moves);
    records.push(cnc::Record::Section { begin: false });
    records
}

/// An upright face, then a side indexed to A90 (the tool along -Y).
fn indexed_stream() -> String {
    let mut r = section(
        "Face",
        vec![
            mv(MoveKind::Rapid, 0.0, 0.0, 25.0, None),
            mv(MoveKind::Feed, 0.0, 0.0, 20.0, None),
            mv(MoveKind::Feed, 30.0, 0.0, 20.0, None),
            mv(MoveKind::Rapid, 30.0, 0.0, 40.0, None),
        ],
    );
    r.extend(section(
        "Side",
        vec![
            on(MoveKind::Rapid, 10.0, 40.0, 90.0),
            on(MoveKind::Feed, 10.0, 20.0, 90.0),
            on(MoveKind::Feed, 40.0, 20.0, 90.0),
            on(MoveKind::Rapid, 40.0, 40.0, 90.0),
        ],
    ));
    cnc::serialize(&r)
}

/// A wrapped section: X+A cuts on a 10 mm radius (G93), one turn long
/// enough to be split into chords, then A-only turns with the tip on the
/// centreline past 360 (G94, degrees per minute), then a section at A0
/// whose index unwinds A at the top of Z.
fn wrapped_stream() -> String {
    let mut moves = vec![on(MoveKind::Rapid, 0.0, 30.0, 0.0), on(MoveKind::Feed, 0.0, 10.0, 0.0)];
    for (x, a) in [(1.0, 3.0), (2.0, 6.0), (3.0, 9.0), (8.0, 29.0)] {
        moves.push(on(MoveKind::Feed, x, 10.0, a));
    }
    for a in [29.0, 119.0, 209.0, 299.0, 389.0, 479.0] {
        moves.push(on(MoveKind::Feed, 8.0, 0.0, a));
    }
    moves.push(on(MoveKind::Rapid, 8.0, 40.0, 479.0));
    let mut r = section("Wrap", moves);
    r.extend(section(
        "Upright",
        vec![on(MoveKind::Rapid, 0.0, 25.0, 0.0), on(MoveKind::Feed, 0.0, 20.0, 0.0)],
    ));
    cnc::serialize(&r)
}

fn post(mch: &Value, stream: &str) -> engine::PostOutput {
    engine::run_with(POST, mch, stream, &json!({"Units": "mm"})).expect("the post runs")
}

fn golden(name: &str, text: &str) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/script_rotary/linuxcnc_rotary_a").join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("dir")).expect("create the golden dir");
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}; create it with WRITE_GOLDEN=1", path.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale; regenerate with WRITE_GOLDEN=1", path.display());
}

fn words(program: &str, letter: char) -> Vec<String> {
    program
        .lines()
        .filter(|l| !l.starts_with('('))
        .flat_map(str::split_whitespace)
        .filter(|w| w.starts_with(letter) && w[1..].starts_with(|c: char| c == '-' || c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

#[test]
fn indexed_a_turns_at_the_top_of_z_then_cuts_in_the_turned_frame() {
    let out = post(&mirrored(FOUR), &indexed_stream());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("indexed.ngc", &out.program);
    // Each section turns A after Z goes up and before its first X/Y move.
    let lines: Vec<&str> = out.program.lines().collect();
    let a90 = lines.iter().position(|l| *l == "G0 A90").expect("G0 A90");
    assert_eq!(lines[a90 - 1], "G53 G0 Z0");
    assert_eq!(words(&out.program, 'A'), ["A0", "A90"]);
}

#[test]
fn simultaneous_a_counts_on_through_360_in_g93_and_unwinds_at_the_next_section() {
    let out = post(&mirrored(FOUR), &wrapped_stream());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    golden("wrapped.ngc", &out.program);
    let a = words(&out.program, 'A');
    assert!(a.contains(&"A479".to_owned()), "A counts on past 360, never rolled over: {a:?}");
    assert_eq!(a.last().map(String::as_str), Some("A0"), "the next section unwinds to A0: {a:?}");
    assert!(out.program.contains("G93 G1 X1 Y0 Z10 A3 F"), "{}", out.program);
    assert!(out.program.lines().any(|l| l.starts_with("G1 A119 F")), "an A-only turn is G94 deg/min");
    let g94 = out.program.lines().position(|l| l == "G94").expect("G94 restated");
    let g93 = out.program.lines().position(|l| l.starts_with("G93")).expect("G93");
    assert!(g93 < g94);
}

#[test]
fn a_tilted_record_on_the_3_axis_machine_is_still_refused_by_name() {
    // The 3-axis file states no safe Z: G30 keeps that refusal out of the pin.
    let out = engine::run_with(POST, &mirrored(THREE), &indexed_stream(), &json!({"Units": "mm", "retractMode": "g30"}))
        .expect("the post runs");
    assert_eq!(
        out.warnings,
        ["tilted move in operation Side - the LinuxCNC post is 3-axis and writes no rotary words"]
    );
    assert!(words(&out.program, 'A').is_empty(), "{}", out.program);
}

#[test]
fn b_and_c_words_are_refused_by_name_on_the_4_axis_machine() {
    for (abc, said) in [([0.0, 30.0, 0.0], "tilt A0 B30 C0"), ([0.0, 0.0, 45.0], "tilt A0 B0 C45")] {
        let stream = cnc::serialize(&section("Lean", vec![mv(MoveKind::Rapid, 0.0, 0.0, 30.0, Some(abc))]));
        let out = post(&mirrored(FOUR), &stream);
        assert_eq!(
            out.warnings,
            [format!("{said} in operation Lean - the A axis about X cannot reach it; the LinuxCNC post writes A only, never a B or C word")]
        );
        assert!(words(&out.program, 'B').is_empty() && words(&out.program, 'C').is_empty(), "{}", out.program);
    }
}

#[test]
fn an_a_that_rolls_over_is_refused_by_name() {
    let mut mch = mirrored(FOUR);
    mch["kinematics"]["static"]["rotaries"][0]["rollover"] = json!(true);
    let out = post(&mch, &indexed_stream());
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("WRAPPED_ROTARY"), "{:?}", out.warnings);
    assert!(words(&out.program, 'A').is_empty(), "{}", out.program);
}
