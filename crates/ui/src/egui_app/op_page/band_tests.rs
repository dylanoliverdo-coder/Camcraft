//! #6441: the band's sub line wraps across lines and scrolls only past its cap.
//! Provenance: our own tests over our own layout; no vendor material.
//! Gate map: covers ui::egui_app::op_page::band.

use egui_kittest::Harness;

use super::super::super::{theme, theme_files};
use super::*;

fn sample(sub: &str) -> Band {
    Band { word: "Needs regenerate", state: Word::Stale, sub: sub.to_owned(), tone: Tone::Warn, details: Vec::new(), busy: None, est: None, see_issues: false }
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

/// #5962 slice 6: each status tone reads as one kit notice tone.
#[test]
fn each_status_tone_maps_to_one_kit_tone() {
    use solidcraft_ui_kit::AssistantTone as K;
    assert!(matches!(kit_tone(Tone::Ok), K::Success));
    assert!(matches!(kit_tone(Tone::Warn), K::Warning));
    assert!(matches!(kit_tone(Tone::Error), K::Error));
    assert!(matches!(kit_tone(Tone::Quiet), K::Neutral));
}

/// What a frame painted: each text with its colour, each filled rect.
struct Painted {
    texts: Vec<(String, egui::Rect, Color32)>,
    rects: Vec<(egui::Rect, Color32)>,
}

fn paint_of(h: &Harness<'_>) -> Painted {
    fn walk(shape: &egui::Shape, out: &mut Painted) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Rect(r) => out.rects.push((r.rect, r.fill)),
            egui::Shape::Text(t) => {
                let section = t.galley.job.sections.first().map(|s| s.format.color);
                let color = t.override_text_color.or(section.filter(|c| *c != Color32::PLACEHOLDER)).unwrap_or(t.fallback_color);
                out.texts.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()), color));
            }
            _ => {}
        }
    }
    let mut out = Painted { texts: Vec::new(), rects: Vec::new() };
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

/// Draw band `b` in a 300 pt column under theme `t`: what it painted, the
/// ground behind it and the kit tokens it drew with.
fn paint_band(t: &theme::Tokens, b: &Band) -> (Painted, Color32, solidcraft_theme::Tokens) {
    let state = State::new();
    let seen = std::cell::RefCell::new(None);
    let mut h = Harness::builder().with_size(Vec2::new(400.0, 240.0)).build_ui(|ui| {
        theme::apply_to(ui.ctx(), t);
        ui.set_max_width(300.0);
        let kit = solidcraft_theme::Tokens::get();
        *seen.borrow_mut() = Some((solidcraft_theme::composite(kit.toolbar, t.viewport), kit));
        draw(ui, &state, t, b, egui::Id::unique("band_paint"), 100.0);
    });
    h.run_steps(2);
    let painted = paint_of(&h);
    drop(h);
    let (ground, kit) = seen.into_inner().expect("a frame ran");
    (painted, ground, kit)
}

/// The built-in tables and every kit theme.
fn every_theme() -> Vec<(String, theme::Tokens)> {
    theme_files::install();
    let mut all = vec![("dark".to_owned(), theme::Tokens::DARK), ("light".to_owned(), theme::Tokens::LIGHT)];
    all.extend(theme_files::kit_themes().iter().map(|k| (k.id.clone(), k.tokens)));
    all
}

const TONES: [Tone; 4] = [Tone::Ok, Tone::Warn, Tone::Error, Tone::Quiet];

/// #5962 slice 6: each text of the band (word, glyph ink, busy word,
/// estimate, sub line, link, Details toggle) reads on the fill that the kit
/// band paints, for each tone in each theme. A band with details and a
/// running generation, and a failed band with its link, are drawn.
#[test]
fn the_band_text_reads_on_the_tone_fill_in_every_theme() {
    for (name, t) in every_theme() {
        for tone in TONES {
            let mut open = sample("short sub line");
            open.tone = tone;
            open.details = vec!["a note".to_owned()];
            open.busy = Some("Generating".to_owned());
            open.est = Some("est 0:48".to_owned());
            let mut failed = sample("105 moves from an earlier run, not current");
            failed.tone = tone;
            failed.state = Word::Failed;
            for (b, texts) in [(&open, vec!["Generating", "Needs regenerate", "\u{b7} est 0:48", "short sub line", "Show 1 details"]), (&failed, vec!["See Issues", "105 moves from an earlier run, not current"])] {
                let (painted, ground, kit) = paint_band(&t, b);
                // The card is drawn in the kit's toolbar colour over the window ground (checked on a rendered shell).
                assert_eq!(ground.a(), 255, "{name}: the ground of the band is opaque");
                let raw = tone_fill(&kit, tone);
                let fill = solidcraft_theme::composite(raw, ground);
                for text in texts {
                    let (_, rect, ink) = painted.texts.iter().find(|(s, _, _)| s == text).unwrap_or_else(|| panic!("{name} {tone:?}: {text} is painted"));
                    assert!(painted.rects.iter().any(|(r, c)| *c == raw && r.contains_rect(*rect)), "{name} {tone:?}: the tone fill is behind {text}");
                    let ratio = contrast::ratio(*ink, fill);
                    assert!(ratio >= contrast::BODY, "{name} {tone:?}: {text} reads {ratio:.2}:1 on its fill");
                }
            }
        }
    }
}

/// #5962 slice 6: the kit band fills the column, so a short sub line
/// does not shrink it and the word is drawn inside the filled band.
#[test]
fn the_band_fills_the_column_width() {
    for (word, sub) in [(Word::Stale, "short"), (Word::Failed, "")] {
        let mut b = sample(sub);
        b.state = word;
        let t = theme::Tokens::DARK;
        let (painted, _, kit) = paint_band(&t, &b);
        let raw = tone_fill(&kit, b.tone);
        let (_, word_rect, _) = painted.texts.iter().find(|(s, _, _)| s == b.word).expect("the word is painted");
        let band = painted.rects.iter().find(|(r, c)| *c == raw && r.contains_rect(*word_rect)).expect("the word is inside the tone fill");
        assert!((band.0.width() - 300.0).abs() < 1.5, "{word:?} band is {} wide, not the column", band.0.width());
    }
}
