//! #6321: the Fanuc lathe post writes G code system A words. A machine
//! file that states system B or C is refused by name, and that program
//! does not carry the system A words G21, G99 or G50. An unstated
//! system stays system A and the header names it.
//!
//! Provenance: the refusal and the header sentence are this repo's
//! own words for the issue's recommended first step. No control manual
//! text.
//!
//! Gate map (M4.4): covers post::post (engine on fanuc-lathe.cps),
//! post::machine (the g code system fact).
//! Lane shape (M4.4): all tests here run in milliseconds.

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::{Coolant, Machine, parse_mch};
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

fn with_system(letter: &str) -> Value {
    let mut mch = lathe_mch();
    let obj = mch.as_object_mut().expect("the mirror is an object");
    let controller = obj.entry("controller").or_insert_with(|| json!({}));
    controller
        .as_object_mut()
        .expect("controller is an object")
        .insert("g_code_system".into(), json!(letter));
    mch
}

fn stream() -> String {
    let records = vec![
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
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Rapid,
            x: 0.0,
            y: 10.0,
            z: 5.0,
            feed: None,
            center: None,
            ccw: false,
            plane: Default::default(),
            abc: None,
        }),
        cnc::Record::Section { begin: false },
    ];
    cnc::serialize(&records)
}

fn has_system_a_words(program: &str) -> bool {
    program.contains("G21")
        || program.contains("G20")
        || program.contains("G99")
        || program.contains("G50")
}

#[test]
fn system_b_and_c_are_refused_by_name_and_write_no_system_a_words() {
    for letter in ["B", "C"] {
        let out = engine::run(LATHE_CPS, &with_system(letter), &stream()).expect("the script runs");
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains(&format!("G code system {letter}"))),
            "{letter}: {:?}",
            out.warnings
        );
        assert!(
            !has_system_a_words(&out.program),
            "{letter} wrote system A words:\n{}",
            out.program
        );
        assert!(
            out.program.contains(&format!("G CODE SYSTEM {letter}")),
            "{letter} header:\n{}",
            out.program
        );
    }
}

#[test]
fn an_unstated_system_names_system_a_and_keeps_its_words() {
    let out = engine::run(LATHE_CPS, &lathe_mch(), &stream()).expect("the script runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program
            .contains("G CODE SYSTEM A, PARAMETER 3401 BITS 6 AND 7 = 0"),
        "{}",
        out.program
    );
    assert!(out.program.contains("G99"), "{}", out.program);
}

#[test]
fn a_stated_system_a_names_system_a() {
    let out = engine::run(LATHE_CPS, &with_system("A"), &stream()).expect("the script runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program
            .contains("G CODE SYSTEM A, PARAMETER 3401 BITS 6 AND 7 = 0"),
        "{}",
        out.program
    );
    assert!(out.program.contains("G21"), "{}", out.program);
}

#[test]
fn a_post_option_names_system_b_and_refuses_it() {
    let out = engine::run_with(
        LATHE_CPS,
        &with_system("A"),
        &stream(),
        &json!({ "gCodeSystem": "B" }),
    )
    .expect("the script runs");
    assert!(
        out.warnings.iter().any(|w| w.contains("G code system B")),
        "{:?}",
        out.warnings
    );
    assert!(!has_system_a_words(&out.program), "{}", out.program);
}

#[test]
fn the_setup_sheet_sentence_names_each_system() {
    use camcraft_post::machine::GCodeSystem;
    assert_eq!(
        GCodeSystem::A.sheet_line(),
        "G code system A, parameter 3401 bits 6 and 7 = 0"
    );
    assert!(GCodeSystem::B.sheet_line().contains("refuses system B"));
    assert!(GCodeSystem::C.sheet_line().contains("refuses system C"));
}

#[test]
fn the_shipped_lathe_file_states_system_a() {
    let text = include_str!("../../../../assets/machines/lathe.mch");
    let m = parse_mch(text).expect("lathe.mch parses");
    assert_eq!(
        m.g_code_system,
        Some(camcraft_post::machine::GCodeSystem::A)
    );
}

#[test]
fn an_unknown_g_code_system_is_refused_by_name() {
    let bad = json!({
        "general": { "model": "T", "kind": "lathe" },
        "controller": { "g_code_system": "nope" }
    });
    let err = parse_mch(&bad.to_string()).expect_err("a typo is refused by the key name");
    assert!(
        err.contains("controller.g_code_system") && err.contains("nope"),
        "{err}"
    );
    let err =
        engine::run(LATHE_CPS, &bad, &stream()).expect_err("the engine refuses the same typo");
    let err = err.to_string();
    assert!(
        err.contains("controller.g_code_system") && err.contains("nope"),
        "{err}"
    );
}
