//! The page status of the property-page form law (#1122, split from
//! `form.rs` for the 400-line law): the one-line coloured status banner
//! that expands on click ([`status_banner`]) and `pane_row`, which draws a
//! row in the visible width of the pane. Immediate-mode layout only: a
//! click is returned to the page, which queues its command.
//!
//! Provenance: our own layout code over egui's layouts (the vendored
//! egui 0.36 docs) and SolidCraft's public kit (MIT OR Apache-2.0 at the
//! pinned rev; decision 655). No vendor material, strings or layouts copied.

use egui::{Label, RichText, Sense, Ui};

/// How a status banner reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Error,
    Quiet,
}

/// The one-line status at the top of a page, drawn by the kit (#5962):
/// the kit's check line for Ok, Warn and Error (a tick, "!" or "x" mark
/// and the line) and its dim status line for Quiet. With `details`, a click
/// expands them as a compact list (view state, never a command).
pub fn status_banner(ui: &mut Ui, id: &str, line: &str, tone: Tone, details: &[String]) {
    let _ = status_banner_located(ui, id, line, tone, details, &[]);
}

/// [`status_banner`] whose detail lines can be links (#261): a detail
/// `i` with `links[i]` true reads as a link (hover says so) and a click
/// on it returns `Some(i)` - the caller decides what it shows. A
/// missing `links` entry is plain text.
pub fn status_banner_located(ui: &mut Ui, id: &str, line: &str, tone: Tone, details: &[String], links: &[bool]) -> Option<usize> {
    let key = banner_key(ui, id);
    let mut open: bool = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(false);
    let arrow = if details.is_empty() {
        ""
    } else if open {
        "v "
    } else {
        "> "
    };
    let text = format!("{arrow}{line}");
    let kit_key = format!("camcraft:banner:{id}");
    let drawn = match tone {
        Tone::Ok => solidcraft_ui_kit::check_status_line(ui, &kit_key, &text, solidcraft_ui_kit::CheckStatus::Ok),
        Tone::Warn => solidcraft_ui_kit::check_status_line(ui, &kit_key, &text, solidcraft_ui_kit::CheckStatus::Warning),
        Tone::Error => solidcraft_ui_kit::check_status_line(ui, &kit_key, &text, solidcraft_ui_kit::CheckStatus::Error),
        Tone::Quiet => solidcraft_ui_kit::status_line(ui, &text, solidcraft_ui_kit::StatusTone::Dim),
    };
    if details.is_empty() {
        return None;
    }
    // The kit's line only hovers; a click toggles the details.
    let r = ui.interact(drawn.rect, key.with("toggle"), Sense::click());
    if r.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_temp(key, open));
    }
    r.on_hover_text(if open { "hide the details" } else { "show the details" });
    if open { banner_details(ui, key, details, links) } else { None }
}

/// The key of a status banner's open flag (view state). The banner and the
/// operation page's status band (#5502) build it the same way, but in
/// different parents, so they do not share the flag in practice; the band's
/// flag is one for all operations.
pub fn banner_key(ui: &Ui, id: &str) -> egui::Id {
    ui.make_persistent_id(("camcraft.banner", id))
}

/// The expanded detail list of a status banner, indented under `key`: a
/// detail `i` with `links[i]` true reads as a link and a click on it
/// returns `Some(i)`. The caller owns the open flag.
pub fn banner_details(ui: &mut Ui, key: egui::Id, details: &[String], links: &[bool]) -> Option<usize> {
    let mut hit = None;
    ui.indent(key, |ui| {
        for (i, d) in details.iter().enumerate() {
            if links.get(i).copied().unwrap_or(false) {
                let r = ui.add(Label::new(RichText::new(d).small().underline()).sense(egui::Sense::click()).wrap());
                if r.on_hover_text("show this move in the viewport").clicked() {
                    hit = Some(i);
                }
            } else {
                ui.add(Label::new(RichText::new(d).small()).wrap());
            }
        }
    });
    hit
}

/// Draw `add` in the visible width of the pane, also when a wider row of the
/// page widened its content (#5962).
pub fn pane_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let room = super::pane_cut(ui);
    ui.scope_builder(egui::UiBuilder::new().max_rect(room), add).inner
}
