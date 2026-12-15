//! The hover tooltip of the Issues pill (#6185, owner decision of #6176):
//! the pill counts the issues, and its tooltip says why, with the same
//! words that the Issues card shows for each row (`IssueRow::cause`), so a
//! reason never has a second text. The kit's status pill has no tooltip
//! of its own, so a hover-only overlay stands over the pill's rectangle.
//! It is click-through (the pill keeps every click) and reads the hover from the pointer, it is a keyboard stop that
//! shows the tooltip on focus, and AccessKit carries the same text as the
//! overlay's description.
//! Provenance: our own code; no HSMWorks material involved.

use egui::{Id, Order, Rect, Sense};

use crate::egui_app::issues_card::rows::IssueRow;

/// The name of the overlay's AccessKit node.
pub(crate) const NAME: &str = "What the Issues pill counts";

/// The tooltip text: the cause of each row of the card, one to a line.
/// Empty when the card has no row.
pub(crate) fn text(rows: &[IssueRow]) -> String {
    rows.iter().map(|r| r.cause.as_str()).collect::<Vec<_>>().join("\n")
}

/// The most lines that the hover tooltip shows (#6185): a project with many
/// issues gets "...and N more" and never a tooltip taller than the view.
const MAX_LINES: usize = 8;
/// The widest the tooltip grows, in points: a long line wraps.
const MAX_WIDTH: f32 = 420.0;

/// `tip` cut to `MAX_LINES` lines, then "...and N more" (pure; a test reads it).
pub(crate) fn capped(tip: &str) -> String {
    let lines: Vec<&str> = tip.lines().collect();
    if lines.len() <= MAX_LINES {
        return tip.to_owned();
    }
    let mut out = lines[..MAX_LINES].join("\n");
    out.push_str(&format!("\n\u{2026}and {} more", lines.len() - MAX_LINES));
    out
}

/// Stand over the pill (`pill` is its rectangle) with the tooltip `tip`.
pub(super) fn show(ctx: &egui::Context, pill: Rect, tip: &str) {
    if tip.is_empty() {
        return;
    }
    let id = Id::NULL.with("issues-pill-tip");
    egui::Area::new(id)
        .order(Order::Background)
        .fixed_pos(pill.min)
        .movable(false)
        .constrain(false)
        .interactable(false)
        .show(ctx, |ui| {
            let r = ui.allocate_rect(pill, Sense::focusable_noninteractive());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, NAME));
            ctx.accesskit_node_builder(r.id, |node| {
                node.set_label(NAME);
                node.set_description(tip);
            });
            // The area is click-through (the pill keeps every click), so
            // the hover is read from the pointer, not from the widget.
            let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| pill.contains(p));
            if over || r.has_focus() {
                egui::Tooltip::always_open(ctx.clone(), r.layer_id, r.id, egui::PopupAnchor::ParentRect(pill))
                    .show(|ui| {
                        ui.set_max_width(MAX_WIDTH);
                        ui.add(egui::Label::new(capped(tip)).wrap());
                    });
            }
        });
    // A click on the pill raises the kit's area: stay above it.
    ctx.move_to_top(egui::LayerId::new(Order::Background, id));
}
