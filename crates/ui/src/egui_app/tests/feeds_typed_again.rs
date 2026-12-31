//! #9636: the page of a Face takes the shown number, typed again, as a given one: its feed, its
//! plunge feed and the two feeds per tooth, in millimetres and in inches. So does a suggestion.
//! Structural only: no golden PNG.
//! Provenance: our own shell harness tests over the app's feed rule.

use camcraft_app::commands::{AddTool, FaceToSize, FaceToSizeSpec};
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::tools::Tool;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::op_tabs::{SEC_FEEDS, adv};
use crate::state::State;

pub(super) type Page = Harness<'static, State>;

/// A document with an open face to size on a mill of S2500 F400: it runs F400 and F100, and stores
/// 1200 and 300. The feeds per tooth are 0.040 and 0.010.
fn document() -> State {
    let mut st = State::new();
    let mill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    let mill = Tool { rpm: 2500.0, feed: 400.0, cutting: Vec::new(), ..mill };
    st.history.execute(&st.world, AddTool::new(&st.world, "MILL", mill).expect("tool"));
    let spec = FaceToSizeSpec::new(Some("F".into()), "MILL".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, None);
    st.history.execute(&st.world, FaceToSize::new(&st.world, &spec).expect("face"));
    st.doc_version += 1;
    st.pending.push_back(CommandKind::Select(Some("F".into())));
    st.ui_target = UiTarget::Operation("F".into());
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!((st.op_ui.name.as_str(), pair(&st.op_ui.params)), ("F", Some((400.0, 100.0))));
    st
}

/// The feed rows of the page over the draft of `st`, as the page draws them.
pub(super) fn feeds_group(st: State) -> Page {
    let mut h = Harness::builder().with_size(egui::Vec2::new(700.0, 2400.0)).build_ui_state(
        |ui, st: &mut State| {
            crate::egui_app::params_page::params_fields(ui, st, SEC_FEEDS);
            crate::egui_app::params_page::params_fields(ui, st, adv(SEC_FEEDS));
            if matches!(st.op_ui.params, OpParams::Face { .. }) {
                crate::egui_app::feeds_page::cutting_group(ui, st, "F");
            }
            crate::egui_app::feeds_page::take_typed_feed(ui, st);
        },
        st,
    );
    h.run_steps(3);
    h
}

pub(super) fn type_in(h: &mut Page, label: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, label).click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, label).type_text(text);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

#[test]
fn the_page_takes_the_shown_number_as_a_given_feed() {
    let open = |feed, plunge_feed| OpenFeeds { feed, plunge_feed };
    for (label, text, want) in [("Feed", "400", ((400.0, 300.0), open(false, true))), ("Plunge feed", "100", ((1200.0, 100.0), open(true, false)))] {
        let mut h = feeds_group(document());
        let drawn = h.state().op_ui.to_store();
        assert_eq!((pair(&drawn.0), drawn.1), (Some((1200.0, 300.0)), open(true, true)), "{label}: drawn only");
        type_in(&mut h, label, text);
        let (stored, left) = h.state().op_ui.to_store();
        assert_eq!((pair(&stored), left), (Some(want.0), want.1), "{label}");
    }
}

#[test]
fn a_feed_per_tooth_typed_again_gives_its_feed() {
    for (label, text, want) in [("Feed per tooth (fz)", "0.040", (400.0, 300.0)), ("Plunge fz", "0.010", (1200.0, 100.0))] {
        let mut h = feeds_group(document());
        type_in(&mut h, label, text);
        let (stored, left) = h.state().op_ui.to_store();
        assert_eq!(pair(&stored), Some(want), "{label}");
        assert_eq!(left, OpenFeeds { feed: label != "Feed per tooth (fz)", plunge_feed: label != "Plunge fz" }, "{label}");
    }
}

/// The text of a rounded number is what the user typed, not the number behind it.
#[test]
fn a_rounded_text_gives_its_own_number() {
    let mut st = document();
    let e = model::find_by_name(&st.world, "MILL").expect("tool");
    let tool = Tool { feed: 404.8, ..model::tool_of(&st.world, &e).expect("tool") };
    st.history.execute(&st.world, camcraft_app::commands::ChangeTool::new(&st.world, "MILL", tool).expect("edit"));
    st.doc_version += 1;
    st.sync_ops_ui();
    let mut h = feeds_group(st);
    type_in(&mut h, "Feed per tooth (fz)", "0.040");
    assert_eq!(pair(&h.state().op_ui.to_store().0), Some((400.0, 300.0)), "0.040 is F400, and F404.8 ran");
}

/// In inches the text is the rounded number of the feed behind it: what the user commits counts.
#[test]
fn an_inch_text_gives_its_own_number() {
    for (label, text, want) in [("Feed", "15.750", (400.05, 300.0)), ("Plunge feed", "3.940", (1200.0, 100.076)), ("Feed per tooth (fz)", "0.0016", (406.4, 300.0))] {
        let mut st = document();
        st.pending.push_back(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
        st.drain_actions();
        st.sync_ops_ui();
        let mut h = feeds_group(st);
        type_in(&mut h, label, text);
        let got = pair(&h.state().op_ui.to_store().0).expect("a Face");
        assert!((got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9, "{label}: {got:?}");
    }
}

/// The suggestion can be the feed that runs already. To take it gives it, so the button is there
/// while nobody gave the feed, and not after that.
#[test]
fn a_suggestion_that_runs_already_can_be_taken() {
    let mut st = document();
    let material = camcraft_app::tools::WorkMaterial::Stainless304;
    st.history.execute(&st.world, camcraft_app::commands::SetWorkMaterial::new(&st.world, Some(material)).expect("material"));
    let s = camcraft_app::cutting::suggest(&st.world, "F").expect("a suggestion");
    let e = model::find_by_name(&st.world, "MILL").expect("tool");
    let tool = Tool { rpm: s.rpm, feed: s.feed, cutting: Vec::new(), ..model::tool_of(&st.world, &e).expect("tool") };
    let set = |st: &mut State, feed: f64| {
        st.history.execute(&st.world, camcraft_app::commands::ChangeTool::new(&st.world, "MILL", Tool { feed, ..tool.clone() }).expect("edit"));
        st.doc_version += 1;
        st.sync_ops_ui();
    };
    set(&mut st, s.feed);
    let f = model::find_by_name(&st.world, "F").expect("F");
    let runs = |st: &State| pair(&model::operation_of(&st.world, &f).expect("F").params).expect("a Face").0;
    assert_eq!(runs(&st), s.feed, "it runs");
    let mut h = feeds_group(st);
    h.get_by_label("Use suggestion").click();
    h.run_steps(2);
    h.state_mut().drain_actions();
    h.state_mut().sync_ops_ui();
    assert_eq!(open_feeds::of(&h.state().world, &f), OpenFeeds { feed: false, plunge_feed: true }, "{}", *h.state().status);
    set(h.state_mut(), s.feed + 300.0);
    assert_eq!(runs(h.state()), s.feed, "it is given");
    set(h.state_mut(), s.feed);
    h.run_steps(2);
    h.get_by_label("Use suggestion").click();
    h.run_steps(2);
    assert!(h.state().pending.is_empty(), "a given feed that is the suggested one: nothing to apply");
}
