//! #5962 slice 4: the page frame - the status banner -
//! draws with the kit's components, in the order the page gives them, and
//! keeps the page's behaviour (the details).
//! Provenance: our own tests over the seam's page frame.

use egui::{Rect, Vec2};
use egui_kittest::kittest::Queryable;

use super::{Tone, status_banner};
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
