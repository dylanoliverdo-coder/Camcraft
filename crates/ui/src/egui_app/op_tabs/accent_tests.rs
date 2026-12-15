//! The label on the accent fill (#659, mkinney's review of PR #5342): the
//! face that draws it matches the contrast tier that grades its ink.
//! Regular text is body text (4.5:1); only a semibold or bold label may
//! take the 3:1 tier (decision 659, "Contrast rule").
//! Provenance: our own tests; no HSMWorks material.

use egui::{FontFamily, RawInput};

use super::{accent_label, tab_bar};
use crate::egui_app::contrast;
use crate::egui_app::theme::Tokens;

/// The tier that a label in `family` must clear.
fn tier(family: &FontFamily) -> f64 {
    if *family == FontFamily::Proportional { contrast::BODY } else { contrast::DIM }
}

fn one_pass(ctx: &egui::Context) {
    ctx.run_ui(RawInput::default(), |_| {}).drop_without_applying_deltas();
}

#[test]
fn the_accent_label_is_semibold_where_its_ink_takes_the_bold_tier() {
    let ctx = egui::Context::default();
    solidcraft_look::fonts::install(&ctx);
    one_pass(&ctx);
    let semibold = FontFamily::Name(solidcraft_ui_kit::type_face::SEMIBOLD_FAMILY.into());
    for t in [Tokens::DARK, Tokens::LIGHT] {
        let (font, ink) = accent_label(&ctx, &t, 13.0);
        assert_eq!(font.family, semibold, "the accent label is drawn semibold");
        let r = contrast::ratio(ink, painted_open_tab(&ctx, &t).1);
        assert!(r >= tier(&font.family), "{r:.2}:1 for {:?}", font.family);
    }
}

#[test]
fn a_regular_accent_label_takes_the_body_tier() {
    // No theme fonts: the semibold family is not bound, so the label is
    // regular and its ink must read as body text.
    let ctx = egui::Context::default();
    one_pass(&ctx);
    for t in [Tokens::DARK, Tokens::LIGHT] {
        let (font, ink) = accent_label(&ctx, &t, 13.0);
        assert_eq!(font.family, FontFamily::Proportional);
        let r = contrast::ratio(ink, painted_open_tab(&ctx, &t).1);
        assert!(r >= tier(&font.family), "{r:.2}:1 regular on the accent fill");
    }
}

/// #5546: the open tab's label and the one filled rect under it, as
/// painted by `tab_bar` in one frame on `t`.
fn painted_open_tab(ctx: &egui::Context, t: &Tokens) -> (egui::Color32, egui::Color32) {
    fn walk(shape: &egui::Shape, texts: &mut Vec<egui::epaint::TextShape>, rects: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::Shape::Text(s) => texts.push(s.clone()),
            egui::Shape::Rect(r) if r.fill.a() > 0 => rects.push(r.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, texts, rects)),
            _ => {}
        }
    }
    let mut out = ctx.run_ui(RawInput::default(), |ui| {
        let mut open = 0;
        tab_bar(ui, camcraft_app::operation::OpType::Contour, &mut open, t);
    });
    out.textures_delta.clear();
    let (mut texts, mut rects) = (Vec::new(), Vec::new());
    out.shapes.iter().for_each(|s| walk(&s.shape, &mut texts, &mut rects));
    let name = super::SECTIONS[0];
    let text = texts.iter().find(|s| s.galley.text() == name).unwrap_or_else(|| panic!("no painted {name:?} label"));
    let at = text.visual_bounding_rect().center();
    let under: Vec<_> = rects.iter().filter(|r| r.rect.contains(at)).collect();
    assert_eq!(under.len(), 1, "one filled rect under the open tab's label, found {under:?}");
    let section = text.galley.job.sections.first().map_or(text.fallback_color, |s| s.format.color);
    let ink = text.override_text_color.unwrap_or(if section == egui::Color32::PLACEHOLDER { text.fallback_color } else { section });
    (ink, under[0].fill)
}

/// #5546: the open tab's label reads 4.5:1 on the fill it is painted on,
/// in both built-in themes, in the semibold face and in the regular one.
#[test]
fn the_open_tab_label_reads_at_the_body_tier_on_its_fill() {
    for fonts in [true, false] {
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let ctx = egui::Context::default();
            if fonts {
                solidcraft_look::fonts::install(&ctx);
            }
            one_pass(&ctx);
            let (ink, fill) = painted_open_tab(&ctx, &t);
            let r = contrast::ratio(ink, fill);
            assert!(r >= contrast::BODY, "{ink:?} on {fill:?} reads {r:.2}:1 (fonts {fonts})");
        }
    }
}
