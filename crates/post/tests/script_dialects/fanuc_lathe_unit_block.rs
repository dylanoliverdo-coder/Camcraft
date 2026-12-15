//! #4351: the Fanuc lathe post writes the unit word (G21, or G20 for an
//! inch document) on a block of its own, and the other opening modal
//! words (G18 G40 G80 G99) on the next block, as the Fanuc mill post has
//! done since #901.
//!
//! Provenance: FANUC Series 0i-F operator's manual B-64604EN-1/01 (lathe
//! system), inch/metric conversion (G20, G21): G20 / G21 is specified
//! alone in a block at the start of the program - the source that the
//! #4130 post audit cites in the issue. The test and its stream are this
//! repo's own.
//!
//! Gate map (M4.4): covers post::post (engine on fanuc-lathe.cps opening
//! block).
//! Lane shape (M4.4): all tests here run in milliseconds.

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::{Coolant, Machine};
use camcraft_post::post::{cnc, engine};
use serde_json::{Value, json};

const LATHE_CPS: &str = include_str!("../../../../assets/posts/fanuc-lathe.cps");

fn lathe_mch() -> Value {
    camcraft_post::post::machine::mirror(&Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(12000.0),
        coolants: vec![Coolant {
            name: "Flood".into(),
            m_code: "M8".into(),
        }],
        ..Default::default()
    })
}

fn stream() -> String {
    let rapid = cnc::MoveRec {
        kind: MoveKind::Rapid,
        x: 0.0,
        y: 10.0,
        z: 5.0,
        feed: None,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: None,
    };
    cnc::serialize(&[
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(1000.0),
        },
        cnc::Record::Param {
            name: "WorkOffset".into(),
            value: json!(1),
        },
        cnc::Record::Tool {
            number: 1,
            name: "OD".into(),
        },
        cnc::Record::Section { begin: true },
        cnc::Record::Move(rapid),
        cnc::Record::Section { begin: false },
    ])
}

/// The unit word is the only word of its block, and the block after it
/// carries the plane, nose-comp cancel, cycle cancel and feed-per-rev
/// words, before any motion.
fn unit_block_alone(units: &str, word: &str) {
    let out = engine::run_with(
        LATHE_CPS,
        &lathe_mch(),
        &stream(),
        &json!({ "Units": units }),
    )
    .expect("posts");
    let p = &out.program;
    let lines: Vec<&str> = p.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.split_whitespace().any(|w| w == word))
        .unwrap_or_else(|| panic!("{units}: no `{word}`:\n{p}"));
    assert_eq!(lines[at], word, "{units}: `{word}` shares its block:\n{p}");
    assert_eq!(
        lines.get(at + 1).copied(),
        Some("G18 G40 G80 G99"),
        "{units}: the modal block follows:\n{p}"
    );
    let is_motion = |l: &&str| {
        l.split_whitespace()
            .any(|w| matches!(w, "G0" | "G00" | "G1" | "G01" | "G28"))
    };
    let first_move = lines.iter().position(is_motion);
    assert!(
        first_move.is_some_and(|f| f > at + 1),
        "{units}: unit and modal blocks before any motion:\n{p}"
    );
}

#[test]
fn a_mm_program_writes_g21_alone_then_the_modal_block() {
    unit_block_alone("mm", "G21");
}

#[test]
fn an_inch_program_writes_g20_alone_then_the_modal_block() {
    unit_block_alone("inch", "G20");
}
