//! The page status and actions of the property-page form law (#1122,
//! split from `form.rs` for the 400-line law and as the home of the
//! page frame that the UI plan #4245 adds): the one-line coloured
//! status banner that expands on click ([`status_banner`]) and the
//! bottom action bar ([`action_bar`]). Immediate-mode layout only: a
//! click is returned to the page, which queues its command.
//!
//! Provenance: our own layout code over egui's layouts (the vendored
//! egui 0.36 docs). No vendor material, strings or layouts copied.

use egui::{Align, Button, Color32, Label, Layout, RichText, Ui, Vec2};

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

/// The one-line coloured status at the top of a page: `line` in its
/// tone's ink; with `details`, a click expands them as a compact list
/// (view state, never a command).
pub fn status_banner(ui: &mut Ui, id: &str, line: &str, ink: Color32, details: &[String]) {
    let _ = status_banner_located(ui, id, line, ink, details, &[]);
}

/// [`status_banner`] whose detail lines can be links (#261): a detail
/// `i` with `links[i]` true reads as a link (hover says so) and a click
/// on it returns `Some(i)` - the caller decides what it shows. A
/// missing `links` entry is plain text.
pub fn status_banner_located(ui: &mut Ui, id: &str, line: &str, ink: Color32, details: &[String], links: &[bool]) -> Option<usize> {
    let key = banner_key(ui, id);
    let mut open: bool = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(false);
    let arrow = if details.is_empty() {
        ""
    } else if open {
        "v "
    } else {
        "> "
    };
    let text = RichText::new(format!("{arrow}{line}")).color(ink).strong();
    // #655: SolidCraft's slim status band - a short accent bar in the
    // tone's ink left of the line, no box or card around it.
    let r = ui
        .horizontal(|ui| {
            ui.add_space(BAND_BAR_W + ui.spacing().item_spacing.x);
            ui.add(Label::new(text).sense(egui::Sense::click()).truncate())
        })
        .inner;
    let bar = egui::Rect::from_min_size(
        egui::pos2(r.rect.left() - BAND_BAR_W - ui.spacing().item_spacing.x, r.rect.top()),
        Vec2::new(BAND_BAR_W, r.rect.height()),
    );
    ui.painter().rect_filled(bar, 1.0, ink);
    if !details.is_empty() && r.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_temp(key, open));
    }
    if !details.is_empty() {
        r.on_hover_text(if open { "hide the details" } else { "show the details" });
    }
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

/// The inks the bar paints with (theme tokens and the colour-vision
/// palette - never literals).
pub struct BarInks {
    pub danger: Color32,
}

/// The bottom action bar: the primary action filled with the accent,
/// the secondaries plain, the destructive ones pushed to the far right
/// in the danger ink. Returns the index of the clicked action.
pub fn action_bar(ui: &mut Ui, actions: &[Action<'_>], inks: &BarInks) -> Option<usize> {
    let mut clicked = None;
    ui.separator();
    let draw = |ui: &mut Ui, i: usize, a: &Action<'_>, clicked: &mut Option<usize>| {
        // #655: the working verbs are SolidCraft kit buttons (its primary
        // fill and white label - a bold label, the 3:1 tier - and its
        // normal button). The destructive ones keep the colour-vision
        // danger ink, a CAM state colour.
        let mut r = match a.kind {
            ActionKind::Primary => super::kit_primary(ui, a.enabled, a.label),
            ActionKind::Secondary => super::kit_button(ui, a.enabled, false, a.label),
            ActionKind::Destructive => {
                let btn = Button::new(RichText::new(a.label).color(inks.danger)).stroke(egui::Stroke::new(1.0, inks.danger));
                ui.add_enabled(a.enabled, btn.min_size(Vec2::new(0.0, 24.0)))
            }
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
