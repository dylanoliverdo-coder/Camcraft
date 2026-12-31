//! Ops proposal 3.1: the Advanced level of a group is folded by default,
//! opens on a click, and opens by itself for a fix that names one of its rows.
//! Gate map: covers ui::egui_app::op_page::advanced, params_page.
//! Provenance: our own tests; no vendor material.

use egui::Vec2;
use egui_kittest::kittest::Queryable;

use camcraft_app::operation::{OpType, seed_params};

use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_HEIGHTS, SEC_PASSES};
use crate::egui_app::test_harness::Harness;
use crate::state::State;

use super::ADVANCED;

fn page(kind: OpType, sec: usize) -> Harness<'static, State> {
    let mut state = State::new();
    state.op_ui.params = seed_params(kind.ordinal());
    let mut h = Harness::builder()
        .with_size(Vec2::new(600.0, 900.0))
        .build_ui_state(move |ui, st: &mut State| crate::egui_app::params_page::params_fields(ui, st, sec), state);
    h.run();
    h
}

#[test]
fn the_plunge_feed_of_a_pocket_waits_behind_advanced() {
    let mut h = page(OpType::Pocket, SEC_FEEDS);
    assert!(h.query_by_label("Feed").is_some(), "the feed is shown");
    assert!(h.query_by_label("Plunge feed").is_none(), "the plunge feed is folded");
    h.get_by_label(ADVANCED).click();
    h.run();
    assert!(h.query_by_label("Plunge feed").is_some(), "Advanced opens it");
}

#[test]
fn corner_and_order_rows_of_a_pocket_wait_behind_advanced() {
    let mut h = page(OpType::Pocket, SEC_PASSES);
    assert!(h.query_by_label("Stepover").is_some());
    assert!(h.query_by_label("Arc turns at corners and links").is_none());
    h.get_by_label(ADVANCED).click();
    h.run();
    assert!(h.query_by_label("Arc turns at corners and links").is_some());
}

#[test]
fn the_plunge_feed_of_a_face_waits_behind_advanced() {
    let mut h = page(OpType::Face, SEC_FEEDS);
    assert!(h.query_by_label("Plunge feed").is_none(), "the plunge feed is folded");
    h.get_by_label(ADVANCED).click();
    h.run();
    assert!(h.query_by_label("Plunge feed").is_some(), "Advanced opens it");
}

#[test]
fn the_retract_and_the_arc_turns_of_a_contour_wait_behind_advanced() {
    for (sec, row) in [(SEC_HEIGHTS, "Retract"), (SEC_PASSES, "Arc turns at corners")] {
        let mut h = page(OpType::Contour, sec);
        assert_eq!(h.query_all_by_label(row).count(), 0, "{row} is folded");
        h.get_by_label(ADVANCED).click();
        h.run();
        assert!(h.query_all_by_label(row).count() > 0, "Advanced opens {row}");
    }
}

#[test]
fn a_fix_that_names_an_advanced_row_opens_the_fold() {
    let mut h = page(OpType::Contour, SEC_FEEDS);
    assert!(h.query_by_label("Plunge feed").is_none());
    crate::egui_app::layout::field_find::request(&h.ctx, "Plunge feed");
    h.run();
    assert!(h.query_by_label("Plunge feed").is_some(), "the fold opened for the fix");
}

#[test]
fn a_kind_with_no_advanced_rows_has_no_fold() {
    let h = page(OpType::Drill, SEC_FEEDS);
    assert!(h.query_by_label(ADVANCED).is_none());
}
