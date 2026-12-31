//! #7048: one Klartext program holds one setup. A setup change in one
//! program (the default between-setups pause, or Run straight on) is refused
//! with the reason and the option that posts it: One file per setup. The
//! re-clamp stop is never dropped and never run through.
//!
//! Provenance: our own fixtures on the contour stream of this suite; no
//! vendor material.

use super::*;

/// The posted error text; a posted program fails the test.
fn refusal(stream: &str) -> String {
    match post(MCH, stream, &Value::Null) {
        Ok(nc) => panic!("a setup change must not post in one program:\n{nc}"),
        Err(e) => e,
    }
}

#[test]
fn a_setup_change_stop_is_refused_by_name_with_the_split_option() {
    // The app writes `PARAM SetupChange <next setup>` before the stop of the
    // setup's last operation. The name reaches the text only cleaned.
    for (ask, shown) in [("Back", "Back"), ("Back/M2", "Back M2")] {
        let stream = STREAM.replace("PARAM Coolant off\n", &format!("PARAM SetupChange {ask}\nPARAM Coolant off\n"));
        let e = refusal(&stream);
        assert!(
            e.contains(&format!(
                "one program requires one setup, blank and preset; setup {shown} follows, and this program cannot hold its re-clamp stop - choose One file per setup under Between setups, so that each setup posts as its own program"
            )),
            "{e}"
        );
        assert!(!e.contains("unsupported parameter"), "{e}");
    }
}

#[test]
fn a_second_setup_in_one_program_names_the_split_option() {
    let second = STREAM.replace("PARAM SetupName Setup1", "PARAM SetupName Setup2").replace("PARAM WorkOffset 2", "PARAM WorkOffset 3");
    let e = refusal(&format!("{STREAM}{second}"));
    assert!(
        e.contains("one program requires one setup, blank and preset; setup Setup2 follows - choose One file per setup under Between setups"),
        "{e}"
    );
}

#[test]
fn one_setup_whose_preset_changes_keeps_the_plain_refusal() {
    // Same setup, another preset: a second file per setup would not help.
    let e = refusal(&format!("{STREAM}{}", STREAM.replace("PARAM WorkOffset 2", "PARAM WorkOffset 3")));
    assert!(e.contains("one program requires one setup, blank and preset"), "{e}");
    assert!(!e.contains("One file per setup"), "{e}");
}
