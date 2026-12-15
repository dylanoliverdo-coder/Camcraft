//! #5502 plan B, the Contour pilot, laid out: the six groups stack in
//! program order above Generate; at 1024 x 640 the last group scrolls into
//! view above the action band, the status band stays in view after the
//! scroll, and a long failure reason never pushes Generate off the card.
//! Gate map: covers ui::egui_app::op_page (plan_b, band, groups).
//! Provenance: our own layout tests over our own shell; no HSMWorks
//! material involved.

use super::layout::leaf_rect;
use super::*;
use crate::egui_app::op_page;

type H = Harness<'static, ShellUi>;

const KIND: camcraft_app::operation::OpType = camcraft_app::operation::OpType::Contour;

fn window(w: f32, h: f32) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(w, h)).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    h
}

fn leaf(h: &H) -> egui::Rect {
    leaf_rect(&h.state().dock, &Tab::Properties).expect("Properties is laid out")
}

fn rect_of(h: &H, label: &str) -> egui::Rect {
    h.get_by_label(label).rect()
}

#[test]
fn the_six_groups_are_in_program_order() {
    let mut h = window(1366.0, 768.0);
    let tab = h.state().state.op_tab;
    h.state_mut().state.op_groups.fold_all(KIND, tab);
    h.run_steps(2);
    let generate = rect_of(&h, "Generate");
    let mut last = f32::NEG_INFINITY;
    for (_, title) in op_page::GROUPS {
        let r = rect_of(&h, title);
        assert!(r.top() > last, "{title} stacks under the group before it");
        assert!(r.bottom() <= generate.top() + 0.5, "{title} sits above Generate");
        last = r.top();
    }
}

#[test]
fn the_last_group_is_reachable_at_1024_by_640_and_the_band_stays_in_view() {
    let mut h = window(1024.0, 640.0);
    for (sec, _) in op_page::GROUPS {
        h.state_mut().state.op_groups.set_open(KIND, sec, true);
    }
    h.run_steps(2);
    h.get_by_label("Accuracy and output").scroll_to_me();
    h.run_steps(3);
    let card = leaf(&h);
    let last = rect_of(&h, "Accuracy and output");
    let generate = rect_of(&h, "Generate");
    assert!(card.contains_rect(last), "the last header scrolls into the card: {last:?} in {card:?}");
    assert!(last.bottom() <= generate.top() + 0.5, "above the action band: {last:?} / {generate:?}");
    // The status band is outside the scroll: the state word stays in view.
    let word = rect_of(&h, "Post refused");
    assert!(card.contains_rect(word), "the state word stays on the card: {word:?} in {card:?}");
}

#[test]
fn a_long_failure_reason_keeps_generate_on_screen_at_1024_by_640() {
    let mut h = window(1024.0, 640.0);
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let reason = format!("Contour1: {}", "the generator refuses this contour for a long reason. ".repeat(11));
    assert!(reason.len() >= 600);
    let err = camcraft_app::commands::CommandError::Machining(reason.clone());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(4);
    let card = leaf(&h);
    let word = rect_of(&h, "Failed");
    let generate = rect_of(&h, "Generate");
    assert!(card.contains_rect(word), "the state word is on the card: {word:?} in {card:?}");
    assert!(card.contains_rect(generate), "Generate is on the card: {generate:?} in {card:?}");
    assert!(h.query_all_by_label_contains(reason.trim_end()).next().is_some(), "the whole reason is in the band, not elided");
}

#[test]
fn a_long_failure_reason_and_an_unresolved_height_keep_generate_on_screen_at_1024_by_640() {
    let mut h = window(1024.0, 640.0);
    {
        use camcraft_app::operation::{Height, HeightReference, OpParams};
        let state = &mut h.state_mut().state;
        let stock = camcraft_app::setup::stock_entity_name(&state.world, None);
        state.pending.push_back(crate::state::CommandKind::DeleteByName(stock));
        state.drain_actions();
        if let OpParams::Contour { top_z, .. } = &mut state.op_ui.params {
            *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        }
    }
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let reason = format!("Contour1: {}", "the generator refuses this contour for a long reason. ".repeat(11));
    let err = camcraft_app::commands::CommandError::Machining(reason);
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(4);
    let card = leaf(&h);
    assert!(h.query_all_by_label_contains("no stock yet").next().is_some(), "the unresolved height note is drawn");
    let word = rect_of(&h, "Failed");
    let generate = rect_of(&h, "Generate");
    assert!(card.contains_rect(word), "the state word is on the card: {word:?} in {card:?}");
    assert!(card.contains_rect(generate), "Generate is on the card: {generate:?} in {card:?}");
}

#[test]
fn a_failed_run_is_one_line_whose_see_issues_link_opens_the_issues_card() {
    // #5889: the failed band is its word and a "See Issues" link, nothing more.
    let mut h = window(1024.0, 640.0);
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining("Contour1: refused".to_owned());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(4);
    let word = rect_of(&h, "Failed");
    // The seed has moves from an earlier run: "See Issues · N moves ...".
    let link = h.query_all_by_label_contains("See Issues").next().expect("the See Issues link").rect();
    // #6191: the "one line within 2 px" pin left; the refusal word and its
    // link stay reachable on the card.
    assert!(word.left() < link.left(), "the word {word:?} comes before the link {link:?}");
    super::fit_rule::reachable_at_min_window(&mut h, "Failed band", super::fit_rule::Room::Leaf(Tab::Properties), &["Failed", "See Issues"]);
    assert!(h.query_all_by_label_contains("details").next().is_none(), "no details row: the reason is in Issues");
    h.state_mut().state.issues_view.reveal = None;
    h.query_all_by_label_contains("See Issues").next().expect("the See Issues link").click();
    h.run_steps(3);
    assert!(h.state().dock.is_open(&Tab::Issues), "the link opens the Issues card");
}
