//! The state on a folded card's header strip (#5888, keeping the #4245 E2
//! rule of #4483): a folded side card stays where it is as the kit's
//! header strip (grip, title, the expand arrow), and the free room of
//! that strip, between the title and the arrow, says what the user must
//! act on - the open operation for Properties, then the state as text with
//! a glyph (`fold_state`). A part that does not fit is clipped at the
//! arrow; the hover text and the accessible name keep all of it. The strip
//! takes no click here: the kit's own arrow opens the card again.
//! Provenance: our own code, specced from the egui 0.3x docs (`Painter`,
//! `Response::widget_info`) and the public header rects of the SolidCraft
//! UI kit's panel runtime; no HSMWorks material involved.

use camcraft_ui_kit::fold::{ChipState, ChipTone};
use egui::{FontId, Pos2, Rect, Sense};
use solidcraft_panel_layout::Zone;
use solidcraft_ui_kit::panel_runtime::egui_rect;

use super::engine::{self, Engine};
use super::fold_state;
use crate::egui_app::theme::Tokens;
use crate::state::State;

/// The gap between the title, the subject, the state and the arrow.
const GAP: f32 = 8.0;

/// What a folded strip says after its title: the subject (the open
/// operation of Properties) and the state line, as one text for the hover
/// and the accessible name. `None` when it says nothing.
fn line_of(subject: Option<&str>, st: Option<&ChipState>) -> Option<String> {
    let mut parts: Vec<String> = subject.map(str::to_owned).into_iter().collect();
    if let Some(st) = st {
        parts.push(st.line());
    }
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

fn tip(title: &str, line: &str, st: Option<&ChipState>) -> String {
    let mut tip = format!("{title}\n{line}");
    if let Some(st) = st.filter(|s| !s.detail.is_empty()) {
        tip.push_str(" - ");
        tip.push_str(&st.detail);
    }
    tip
}

/// The width the kit gives a header title (its own measure: the heading
/// text, two side paddings, the grip and its gap).
fn title_width(ui: &egui::Ui, title: &str) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    let font = solidcraft_ui_kit::type_face::semibold(t.font_heading);
    let text = ui.fonts_mut(|f| f.layout_no_wrap(title.to_owned(), font, t.form_ink).size().x);
    text.ceil() + 2.0 * t.space_12 + t.space_10 + t.space_8
}

/// Paint the state into the header strip of each folded side card, after
/// the cards drew. Only a folded card reads its state, so an open
/// workspace pays nothing here.
pub(super) fn paint(ui: &mut egui::Ui, engine: &Engine, state: &State, pal: &Tokens) {
    let Some(frame) = engine.frame() else { return };
    for s in frame.layout.sections.iter().filter(|s| s.collapsed && matches!(s.zone, Zone::Left | Zone::Right)) {
        let Some(tab) = engine::tab_of(&s.instance.0) else { continue };
        let subject = fold_state::subject(state, &tab);
        let st = fold_state::of(state, &tab);
        let Some(line) = line_of(subject.as_deref(), st.as_ref()) else { continue };
        let header = egui_rect(s.header);
        // The title slot runs to the controls; the title itself is as wide
        // as the kit measures it (grip, padding and the heading text).
        let title_w = title_width(ui, tab.title());
        let left = s.title.map_or(header.left(), |t| egui_rect(t).right().min(header.left() + title_w)) + GAP;
        let controls = [s.collapse, s.close, Some(s.menu)].into_iter().flatten().map(egui_rect).filter(|r| r.width() > 0.0);
        let right = controls.map(|r| r.left()).fold(header.right(), f32::min) - GAP;
        let slot = Rect::from_min_max(Pos2::new(left, header.top()), Pos2::new(right, header.bottom()));
        if !slot.is_finite() || slot.width() < 2.0 * GAP {
            continue;
        }
        let size = pal.font_row;
        let fmt = |c| egui::TextFormat::simple(FontId::proportional(size), c);
        // Each part is its own text, as on the #5230 pill: the subject,
        // then the state line (glyph, space, text) as one run.
        let mut parts = Vec::new();
        if let Some(subject) = &subject {
            let mut job = egui::text::LayoutJob::default();
            job.append(subject, 0.0, fmt(pal.text));
            parts.push(job);
        }
        if let Some(st) = &st {
            let glyph_ink = match st.tone {
                ChipTone::Ok => pal.text_dim,
                ChipTone::Attention => pal.warn_ink,
            };
            let mut job = egui::text::LayoutJob::default();
            job.append(st.glyph(), 0.0, fmt(glyph_ink));
            job.append(" ", 0.0, fmt(pal.text));
            job.append(&st.text, 0.0, fmt(pal.text_dim));
            parts.push(job);
        }
        let painter = ui.painter_at(slot);
        let mut x = slot.left();
        for mut job in parts {
            let room = slot.right() - x;
            if room <= 0.0 {
                break;
            }
            // A part that does not fit ends in an ellipsis at the arrow.
            job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
            let galley = ui.painter().layout_job(job);
            let w = galley.size().x;
            painter.galley(Pos2::new(x, slot.center().y - galley.size().y / 2.0), galley, pal.text);
            x += w + GAP;
        }
        let id = egui::Id::unique(("fold-header-state", tab.title()));
        let resp = ui.interact(slot, id, Sense::hover());
        let label = format!("{} folded: {line}", tab.title());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
        resp.on_hover_text(tip(tab.title(), &line, st.as_ref()));
    }
}
