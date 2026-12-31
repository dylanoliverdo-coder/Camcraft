//! #4352: pin the generated wire ISO program tail across AWT and stop options.

use super::*;

const TAPER_OFF: &str = "N101m101";
const CUT: &str = "M+102 ; G91";

fn machine_with_tip(tip: Option<&str>) -> String {
    let mut machine: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let codes = machine["edm"]["codes"].as_object_mut().expect("codes");
    codes.insert("taper_off".into(), serde_json::json!(TAPER_OFF));
    codes.insert("cut".into(), serde_json::json!(CUT));
    if let Some(tip) = tip {
        codes.insert("tip_disposal".into(), serde_json::json!(tip));
    } else {
        codes.remove("tip_disposal");
    }
    machine.to_string()
}

fn post_tail(machine: &str, after: AfterOperation) -> String {
    let world = punch_doc_with(machine, Vec::new(), 3.0, after);
    post_text(&world).lines().skip_while(|line| *line != TAPER_OFF).collect::<Vec<_>>().join("\n")
}

#[test]
fn awt_posts_without_tip_disposal() {
    let machine = machine_with_tip(None);
    assert_eq!(post_tail(&machine, AfterOperation::None), format!("{TAPER_OFF}\n{CUT}\nM30\n%"));
}

#[test]
fn awt_end_sequence_preserves_tip_disposal_and_stop_codes() {
    let tip = "M#140";
    let machine = machine_with_tip(Some(tip));
    for (after, end) in [
        (AfterOperation::None, "M30"),
        (AfterOperation::ProgramStop, "M00\nM30"),
        (AfterOperation::OptionalStop, "M01\nM30"),
    ] {
        assert_eq!(post_tail(&machine, after), format!("{TAPER_OFF}\n{CUT}\n{tip}\nG90\n{end}\n%"), "{after:?}");
    }

    let comment = "/9N103 ; M103 G91";
    let machine = machine_with_tip(Some(comment));
    assert_eq!(
        post_tail(&machine, AfterOperation::OptionalStop),
        format!("{TAPER_OFF}\n{CUT}\n{comment}\nM01\nG90\nM30\n%")
    );

    let tip = "G[90]M#140";
    let machine = machine_with_tip(Some(tip));
    assert_eq!(post_tail(&machine, AfterOperation::OptionalStop), format!("{TAPER_OFF}\n{CUT}\n{tip}\nM01\nM30\n%"));
}
