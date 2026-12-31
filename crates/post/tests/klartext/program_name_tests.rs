//! #7049: the `BEGIN PGM` and `END PGM` name of program k of a split export,
//! on the iTNC 530 and on the TNC 640 (the same script, a synthetic TNC 640
//! identity of the Picomax). A stated number is the name; without one,
//! program 1 is CAMCRAFT and program k > 1 is CAMCRAFT<k>, so no two files of
//! one export share a name. The app's `klartext_program_name` states the
//! same rule (pinned against the posted files in the app's klartext suite).
//! Provenance: the iTNC 530 user's manual (BEGIN PGM name MM); our own fixtures.

use super::*;

use camcraft_post::post::ProgramId;

fn names(mch: &str, number: u32, numbered: bool) -> (String, String) {
    let machine = machine::mirror(&parse_mch(mch).unwrap());
    let script = std::fs::read_to_string(recorded::repo().join("assets/posts").join(SCRIPT)).unwrap();
    let id = ProgramId { number, numbered, ..Default::default() };
    let out = engine::run_program_with(&script, &machine, STREAM, &Value::Null, &id).unwrap();
    let name = |prefix: &str| {
        let line = out.program.lines().find(|l| l.contains(prefix)).unwrap();
        line.split_whitespace().skip_while(|w| *w != "PGM").nth(1).unwrap().to_owned()
    };
    (name("BEGIN PGM"), name("END PGM"))
}

#[test]
fn program_k_of_a_split_export_has_its_own_name_on_both_controls() {
    let mut tnc640: Value = serde_json::from_str(MCH).unwrap();
    tnc640["controller"]["identity"] = serde_json::json!({ "model": "TNC 640", "nc_software": "340595-18" });
    let tnc640 = tnc640.to_string();
    for mch in [MCH, tnc640.as_str()] {
        for (number, numbered, expected) in [
            (1, false, "CAMCRAFT"),
            (2, false, "CAMCRAFT2"),
            (12, false, "CAMCRAFT12"),
            (203, true, "203"),
            (204, true, "204"),
            (1, true, "1"),
        ] {
            let (begin, end) = names(mch, number, numbered);
            assert_eq!((begin.as_str(), end.as_str()), (expected, expected), "program {number} numbered {numbered}");
        }
    }
}
