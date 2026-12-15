//! #6441: the band's sub line wraps across lines and scrolls only past its cap.
//! Provenance: our own tests over our own layout; no vendor material.
//! Gate map: covers ui::egui_app::op_page::band.

use egui_kittest::Harness;

use super::*;

fn sample(sub: &str) -> Band {
    Band { word: "Needs regenerate", state: Word::Stale, sub: sub.to_owned(), tone: Tone::Warn, details: Vec::new(), busy: None, est: None }
}

/// The height the band takes in a 300 pt wide column, with sub line cap `cap`.
fn band_height(sub: &str, cap: f32) -> f32 {
    let state = State::new();
    let pal = super::super::super::theme::current();
    let b = sample(sub);
    let height = std::cell::Cell::new(0.0_f32);
    let mut h = Harness::new_ui(|ui| {
        ui.set_max_width(300.0);
        let r = ui.scope(|ui| {
            draw(ui, &state, &pal, &b, egui::Id::unique("band_test"), cap);
        });
        height.set(r.response.rect.height());
    });
    h.run();
    height.get()
}

const LONG: &str = "the geometry or tool inputs changed since it was generated \u{b7} 120 moves cached, not current \
                    and a second long clause that needs more than one line of the column to read in full";

#[test]
fn a_long_reason_wraps_across_lines_before_any_scroll() {
    let one = band_height("short", 400.0);
    let many = band_height(LONG, 400.0);
    assert!(many >= one + 30.0, "the long reason takes more lines: {many} vs {one}");
}

#[test]
fn the_sub_line_scrolls_only_past_its_cap() {
    let roomy = band_height(LONG, 400.0);
    let capped = band_height(LONG, 20.0);
    assert!(capped + 20.0 < roomy, "a small cap scrolls inside it: {capped} vs {roomy}");
}
