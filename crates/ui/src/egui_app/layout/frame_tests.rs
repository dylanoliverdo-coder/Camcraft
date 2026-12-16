//! #5962 slice 4: the page frame - the status banner and the action bar -
//! draws with the kit's components, in the order the page gives them, and
//! keeps the page's behaviour (a click, a disabled verb, the details).
//! Provenance: our own tests over the seam's page frame.

use egui::{Rect, Vec2};
use egui_kittest::kittest::Queryable;

use super::{Action, ActionKind, Tone, action_bar, status_banner};
use crate::egui_app::test_harness::Harness;

/// The kit publishes the rect of a line it draws: the banner's own key for
/// a tick, "!" or "x" line, the line's text for the dim line.
fn kit_line(id: &str, tone: Tone, text: &str) -> Option<Rect> {
    match tone {
        Tone::Quiet => solidcraft_ui_registry::rect_of(&format!("dialog:status:{text}")),
        _ => solidcraft_ui_registry::rect_of(&format!("camcraft:banner:{id}")),
    }
}

/// Each tone is one kit line with its words, and the lines keep the order
/// that the page drew them in (a dropped or swapped line fails here).
#[test]
fn each_tone_draws_one_kit_line_in_page_order() {
    let rows = [
        ("frame_ok", Tone::Ok, "OK \u{b7} 120 moves"),
        ("frame_warn", Tone::Warn, "Review \u{b7} 120 moves"),
        ("frame_err", Tone::Error, "Failed \u{b7} see Issues"),
        ("frame_quiet", Tone::Quiet, "Status: never generated"),
    ];
    let mut h = Harness::builder().with_size(Vec2::new(480.0, 240.0)).build_ui(move |ui| {
        for (id, tone, text) in rows {
            status_banner(ui, id, text, tone, &[]);
        }
    });
    h.run();
    let mut last_top = f32::MIN;
    for (id, tone, text) in rows {
        assert!(h.query_by_label_contains(text).is_some(), "{text} is drawn");
        let r = kit_line(id, tone, text).unwrap_or_else(|| panic!("{id}: not drawn by the kit"));
        assert!(r.top() > last_top, "{id}: below the line before it");
        last_top = r.top();
    }
}

/// A banner without details has no toggle; with details a click opens and
/// closes the list, and the arrow in front of the line follows it.
#[test]
fn a_banner_with_details_toggles_and_one_without_does_not() {
    let details = ["warning: first".to_owned()];
    let mut h = Harness::builder().with_size(Vec2::new(480.0, 200.0)).build_ui(move |ui| {
        status_banner(ui, "frame_plain", "OK plain", Tone::Ok, &[]);
        status_banner(ui, "frame_fold", "Review folded", Tone::Warn, &details);
    });
    h.run();
    assert!(h.query_by_label("OK plain").is_some(), "no arrow in front of a banner without details");
    assert!(h.query_by_label_contains("first").is_none(), "closed: no detail line");
    h.get_by_label_contains("> Review folded").click();
    h.run();
    assert!(h.query_by_label_contains("first").is_some(), "a click opens the details");
    h.get_by_label_contains("v Review folded").click();
    h.run();
    assert!(h.query_by_label_contains("first").is_none(), "a second click closes them");
}

fn bar() -> [Action<'static>; 4] {
    let act = |label, kind, enabled| Action { label, kind, enabled, hint: None, why_not: None };
    [
        act("Generate", ActionKind::Primary, true),
        act("Close", ActionKind::Secondary, true),
        act("Inspect", ActionKind::Secondary, false),
        act("Delete operation", ActionKind::Destructive, true),
    ]
}

fn bar_harness() -> Harness<'static, Option<usize>> {
    Harness::builder().with_size(Vec2::new(600.0, 200.0)).build_ui_state(
        |ui, hit: &mut Option<usize>| {
            if let Some(i) = action_bar(ui, &bar()) {
                *hit = Some(i);
            }
        },
        None,
    )
}

/// Every verb is a kit button (the kit publishes each one), in the order of
/// the page: the working verbs on one row left to right, the destructive one
/// on its own row below, at the right.
#[test]
fn every_verb_is_a_kit_button_and_the_order_holds() {
    let mut h = bar_harness();
    h.run();
    let at = |label: &str| {
        solidcraft_ui_registry::rect_of(&format!("dialog:button::{label}")).unwrap_or_else(|| panic!("{label}: not a kit button"))
    };
    let (generate, close, inspect, delete) = (at("Generate"), at("Close"), at("Inspect"), at("Delete operation"));
    assert!(generate.right() <= close.left() && close.right() <= inspect.left(), "working verbs in page order");
    assert!((generate.center().y - close.center().y).abs() < 1.0, "on one row");
    assert!(delete.top() >= close.bottom(), "the destructive verb sits on its own row");
    assert!(delete.right() > close.right(), "and at the right");
}

/// A click returns the index of its verb (also of the destructive one); a
/// disabled verb returns nothing.
#[test]
fn a_click_returns_its_verbs_index_and_a_disabled_verb_none() {
    for (label, want) in [("Generate", 0), ("Close", 1), ("Delete operation", 3)] {
        let mut h = bar_harness();
        h.run();
        h.get_by_label(label).click();
        h.run();
        assert_eq!(*h.state(), Some(want), "{label}");
    }
    let mut h = bar_harness();
    h.run();
    h.get_by_label("Inspect").click();
    h.run();
    assert_eq!(*h.state(), None, "a disabled verb does not click");
}
