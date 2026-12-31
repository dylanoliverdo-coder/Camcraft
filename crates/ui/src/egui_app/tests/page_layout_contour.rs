//! #5502 plan B, the Contour pilot, laid out: the six groups stack in
//! program order above Generate; at 1024 x 640 the last group scrolls into
//! view above the action band, the status band stays in view after the
//! scroll, and a long failure reason never pushes Generate off the card.
//! Gate map: covers ui::egui_app::op_page (plan_b, band, groups).
//! Provenance: our own layout tests over our own shell; no HSMWorks
//! material involved.

use egui::accesskit::Action;
use egui_kittest::kittest::NodeT;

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

/// The rectangle of the text `label` on the Properties card (the open Issues
/// card says the same state word on its rows).
fn rect_of(h: &H, label: &str) -> egui::Rect {
    let card = leaf(h);
    h.query_all_by_label(label).map(|n| n.rect()).find(|r| card.contains_rect(*r)).unwrap_or_else(|| panic!("no {label:?} on the Properties card"))
}

#[test]
fn the_six_groups_are_in_program_order() {
    let mut h = window(1366.0, 768.0);
    let tab = h.state().state.op_tab;
    h.state_mut().state.op_groups.fold_all(KIND, tab);
    h.run_steps(2);
    let generate = rect_of(&h, "Generate");
    let mut last = f32::NEG_INFINITY;
    for title in op_page::names_of(KIND).into_iter().map(|(_, group)| group.name()) {
        let r = rect_of(&h, title);
        assert!(r.top() > last, "{title} stacks under the group before it");
        assert!(r.bottom() <= generate.top() + 0.5, "{title} sits above Generate");
        last = r.top();
    }
}

#[test]
fn the_last_group_is_reachable_at_1024_by_640_and_the_band_stays_in_view() {
    let mut h = window(1024.0, 640.0);
    for (sec, _) in op_page::names_of(KIND) {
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
    let word = rect_of(&h, "Refused");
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
fn the_failed_runs_see_issues_link_opens_the_issues_card() {
    let mut h = window(1024.0, 640.0);
    refuse_generation(&mut h);
    let word = rect_of(&h, "Failed");
    let link = rect_of(&h, "See Issues");
    assert!(link.top() >= word.bottom(), "the link {link:?} is below the state word {word:?}");
    super::fit_rule::reachable_at_min_window(&mut h, "Failed band", super::fit_rule::Room::Leaf(Tab::Properties), &["Failed", "See Issues"]);
    assert!(h.query_all_by_label_contains("details").next().is_none(), "no details row: the reason is in Issues");
    h.state_mut().state.issues_view.reveal = None;
    h.get_by_label("See Issues").click();
    h.run_steps(3);
    assert!(h.state().dock.is_open(&Tab::Issues), "the link opens the Issues card");
}

fn refuse_generation(h: &mut H) {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining("Contour1: refused".to_owned());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(4);
}

#[test]
fn a_running_generation_puts_the_issues_link_below_the_headline() {
    let mut h = window(1366.0, 768.0);
    refuse_generation(&mut h);
    let (_tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(3);

    let link = h.query_all_by_label_contains("See Issues").next().expect("the See Issues link");
    let link_rect = link.rect();
    for label in ["Generating", "last run failed"] {
        let word = rect_of(&h, label);
        assert!(link_rect.top() >= word.bottom(), "the link {link_rect:?} is below {label} {word:?}");
    }

    let link = h.get_by_label("See Issues");
    assert!(link.accesskit_node().data().supports_action(Action::Focus));
    assert!(link.accesskit_node().data().supports_action(Action::Click));
    let moves = h.query_all_by_label_contains("moves from an earlier run, not current").next().expect("the earlier run's move count");
    assert!(!moves.accesskit_node().data().supports_action(Action::Click));
}

#[test]
fn a_running_headline_survives_theme_resize_and_a_folded_pane() {
    let mut h = window(1366.0, 768.0);
    super::operation_state::generate_shallow(&mut h);
    let (_tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let (_, progress) = h.state().state.gen_jobs.running_handles().expect("running retry");
    progress.add_steps(1024);
    h.run_steps(3);

    assert!(h.state_mut().dock.fold(&Tab::Properties));
    h.run_steps(3);
    assert!(h.query_by_label("was up to date").is_none());
    assert!(h.state().state.gen_jobs.busy());
    h.state_mut().dock.unfold(&Tab::Properties);
    h.set_size(Vec2::new(730.0, 720.0));
    h.state_mut().dock.set_width(&Tab::Properties, 210.0);

    for theme in [ThemeRef::Named("light".to_owned()), ThemeRef::Dark] {
        theme_set(&mut h.state_mut().state.session_prefs, &theme);
        h.run_steps(3);
        let room = leaf(&h);
        // A wrapped label allocates a separate interaction rect for each
        // line. Check the actual text against the clip for the whole shape.
        for label in ["Generating step 1024", "was up to date", "est "] {
            assert!(h.output().shapes.iter().any(|clipped| {
                text_fits(&clipped.shape, label, room.intersect(clipped.clip_rect).expand(1.0))
            }), "{label:?} is painted whole inside Properties in {theme:?}");
        }
        super::fit_rule::assert_reachable(&mut h, "a narrow running status band", room, &["Generate"]);
    }
}

fn text_fits(shape: &egui::Shape, label: &str, room: egui::Rect) -> bool {
    match shape {
        egui::Shape::Text(text) => text.galley.text().contains(label) && room.contains_rect(text.visual_bounding_rect()),
        egui::Shape::Vec(shapes) => shapes.iter().any(|shape| text_fits(shape, label, room)),
        _ => false,
    }
}
