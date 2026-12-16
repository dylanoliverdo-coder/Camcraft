//! The page status and actions of the property-page form law (#1122,
//! split from `form.rs` for the 400-line law and as the home of the
//! page frame that the UI plan #4245 adds): the one-line coloured
//! status banner that expands on click ([`status_banner`]) and the
//! bottom action bar ([`action_bar`]). Immediate-mode layout only: a
//! click is returned to the page, which queues its command.
//!
//! Provenance: our own layout code over egui's layouts (the vendored
//! egui 0.36 docs) and SolidCraft's public kit (MIT OR Apache-2.0 at the
//! pinned rev; decision 655). No vendor material, strings or layouts copied.

use egui::{Align, Label, Layout, RichText, Sense, Ui, Vec2};

/// Width of the status band's accent bar (#655).
pub(crate) const BAND_BAR_W: f32 = 3.0;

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

/// An action bar button's role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Primary,
    Secondary,
    Destructive,
}

/// One action bar button.
pub struct Action<'a> {
    pub label: &'a str,
    pub kind: ActionKind,
    pub enabled: bool,
    /// Hover text while enabled.
    pub hint: Option<&'a str>,
    /// Why it is disabled (hover text while disabled).
    pub why_not: Option<&'a str>,
}

/// The bottom action bar: the primary action filled with the accent,
/// the secondaries plain, the destructive ones pushed to the far right
/// in the danger ink. Returns the index of the clicked action.
pub fn action_bar(ui: &mut Ui, actions: &[Action<'_>]) -> Option<usize> {
    let mut clicked = None;
    ui.separator();
    let draw = |ui: &mut Ui, i: usize, a: &Action<'_>, clicked: &mut Option<usize>| {
        // #5962: each verb is a kit button: the primary fill, the normal
        // button, the kit's outlined danger button for a destructive one.
        let mut r = match a.kind {
            ActionKind::Primary => super::kit_primary(ui, a.enabled, a.label),
            ActionKind::Secondary => super::kit_button(ui, a.enabled, false, a.label),
            ActionKind::Destructive => super::kit_danger(ui, a.enabled, a.label),
        };
        if let Some(h) = a.hint {
            r = r.on_hover_text(h);
        }
        if let Some(w) = a.why_not {
            r = r.on_disabled_hover_text(w);
        }
        if r.clicked() {
            *clicked = Some(i);
        }
    };
    // The working verbs wrap on a narrow pane; the destructive ones sit
    // apart on their own row, at the right.
    ui.horizontal_wrapped(|ui| {
        for (i, a) in actions.iter().enumerate().filter(|(_, a)| a.kind != ActionKind::Destructive) {
            draw(ui, i, a, &mut clicked);
        }
    });
    // #4835: with no destructive action there is no right-hand row. An
    // empty right-to-left row still takes space, and in an auto-sized
    // window (the guides) it moved the content between frames.
    // The row is one button high: a right-to-left layout over the whole
    // remaining height centred the button in it, so the bar took all of
    // the room under it and could not be measured (UX review 4 Dec).
    if actions.iter().any(|a| a.kind == ActionKind::Destructive) {
        let row = Vec2::new(ui.available_width(), ui.spacing().interact_size.y.max(24.0));
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            for (i, a) in actions.iter().enumerate().filter(|(_, a)| a.kind == ActionKind::Destructive) {
                draw(ui, i, a, &mut clicked);
            }
        });
    }
    clicked
}
