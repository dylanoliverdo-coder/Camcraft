//! #7017: the Browser footer and the Properties pane give the same first
//! setup steps, in the same order, from one source list; Properties adds
//! no machine button (#6570).
//! Gate map: covers ui::egui_app::first_steps, browser_pane (the footer)
//! and op_page::no_operation_page.
//! Provenance: our own tests; no HSMWorks material involved.

use super::pane_fold::harness as blank;
use super::*;
use crate::egui_app::first_steps::{self, HEADING, STEPS};

#[test]
fn the_steps_are_the_four_setup_controls_in_order() {
    let names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
    assert_eq!(names, ["Machine", "Stock", "Origin (WCS)", "Tools"]);
    assert_eq!(first_steps::lines()[0], "1. Machine (choose the machine for the setup)");
    assert_eq!(first_steps::lines()[2], "3. Origin (WCS) (Setup ribbon, Origin)");
    assert!(STEPS.iter().all(|s| !s.control.is_empty()), "each step names its control");
}

#[test]
fn browser_and_properties_each_draw_every_step_and_the_heading() {
    let h = blank();
    for line in first_steps::lines() {
        assert_eq!(h.query_all_by_label(line.as_str()).count(), 2, "Browser and Properties both draw {line}");
    }
    assert_eq!(h.query_all_by_label(HEADING).count(), 2, "both panes draw the heading");
}

#[test]
fn the_guide_adds_no_machine_button_to_properties() {
    let h = blank();
    assert_eq!(h.query_all_by_label("Choose machine").count(), 0, "machine selection leaves Properties (#6570)");
}
