//! A part-in-spindle program says what no check covers (#5722): the
//! collet nose and the neighbouring table tools. The line is visible,
//! blocks nothing, and a normal milling setup does not carry it.
//! Gate map (M4.4): covers app::part_in_spindle, app::posting.
use super::*;

use super::post_section::{bench, face, LEFT};

fn line(world: &World) -> String {
    posting::verification_report(world).not_judged.unwrap_or_default()
}

fn assert_names_the_gap(text: &str) {
    for words in ["part-in-spindle", "'Setup1'", "collet nose", "table tools", "not checked", "not a pass"] {
        assert!(text.contains(words), "the line must say '{words}': {text:?}");
    }
}

#[test]
fn a_part_in_spindle_post_says_the_collet_and_table_tools_were_not_checked() {
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("station"));
    assert!(!line(&world).contains("collet nose"), "no operation, nothing to say: {:?}", line(&world));
    face(&world, &mut h, "F1", LEFT);

    let report = posting::verification_report(&world);
    assert!(report.problems.is_empty(), "the line blocks nothing: {:?}", report.problems);
    assert_names_the_gap(report.not_judged.as_deref().unwrap_or_default());

    let out = std::env::temp_dir().join(format!("camcraft-5722-{}.nc", std::process::id()));
    let posted = posting::post_script(&world, &out, TORMACH_MILL);
    let _ = std::fs::remove_file(&out);
    let posted = posted.expect("the program posts");
    assert_names_the_gap(posted.not_judged.as_deref().unwrap_or_default());
    assert!(!posted.program.contains("not checked"), "the line is not NC text:\n{}", posted.program);
}

#[test]
fn a_normal_milling_setup_carries_no_part_in_spindle_line() {
    let (world, mut h) = mill_bar();
    h.execute(&world, create(&world, "D1", DRILL, drill(vec![])).expect("a drill on a plain mill"));
    h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
    let text = line(&world);
    assert!(!text.contains("part-in-spindle") && !text.contains("collet"), "{text:?}");
}
