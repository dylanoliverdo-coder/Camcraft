//! The mark on the field that fixes an issue (flow design 2.7): the Issues
//! card's button lands on a field of the operation page, and the field stays
//! marked, so the user sees it beside the reason in the card. The mark is
//! the kit's flagged outline (`checked_field`) and its attention dot, round
//! any control: a combo, a number, a tool. It is view state: one slot of
//! egui temp data, no list, nothing that grows, never a command.
//!
//! The mark goes when the document changes (the user corrected something)
//! or when the page of another operation draws.
//! Provenance: our own design over SolidCraft's public kit (MIT OR
//! Apache-2.0 at the pinned rev; decision 655); no HSMWorks material.

use egui::{Context, Id, Rect, Ui};

/// The marked field: the row's key, its section, the page that has it and
/// the document revision it was marked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mark {
    label: &'static str,
    section: usize,
    page: Id,
    doc: u64,
    /// The last frame its page drew: a row of another page never answers.
    seen: u64,
}

fn key() -> Id {
    Id::unique("camcraft.field_mark")
}

fn read(ctx: &Context) -> Option<Mark> {
    ctx.data(|d| d.get_temp::<Mark>(key()))
}

/// Mark the row `label` of section `section` on the page of operation `page`.
pub fn set(ctx: &Context, page: &str, label: &'static str, section: usize, doc: u64) {
    let mark = Mark { label, section, page: Id::unique(page), doc, seen: ctx.cumulative_frame_nr() };
    ctx.data_mut(|d| d.insert_temp(key(), mark));
}

/// The page of operation `page` draws this frame, before its rows: the mark
/// stays for its own page and document revision, else it goes.
pub fn on_page(ctx: &Context, page: &str, doc: u64) {
    let Some(mut mark) = read(ctx) else { return };
    if mark.page != Id::unique(page) || mark.doc != doc {
        ctx.data_mut(|d| d.remove::<Mark>(key()));
        return;
    }
    mark.seen = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(key(), mark));
}

/// The section that holds the marked field of the page being drawn.
pub fn section(ctx: &Context) -> Option<usize> {
    read(ctx).filter(|m| m.seen == ctx.cumulative_frame_nr()).map(|m| m.section)
}

/// The Top height. A refusal that names the Bottom says that the top is below
/// it, and either of the two can be the wrong one: both rows get the mark.
pub const TOP: &str = "Top Z";
/// The finished face of a Face.
pub const CUT: &str = "Cut Z";

fn marks(marked: &str, label: &str) -> bool {
    marked == label || (label == TOP && marked == camcraft_app::machining2d::GenError::BOTTOM_FIELD)
}

/// Whether the row `label` of the page being drawn is marked.
pub fn is(ctx: &Context, label: &str) -> bool {
    read(ctx).is_some_and(|m| marks(m.label, label) && m.seen == ctx.cumulative_frame_nr())
}

/// Draw the mark round `control`, when the row `label` is the marked one.
pub fn paint(ui: &Ui, label: &str, control: Rect) {
    if !is(ui.ctx(), label) {
        return;
    }
    let t = solidcraft_theme::Tokens::get();
    ui.painter().rect_stroke(control.expand(1.0), t.control_radius, egui::Stroke::new(1.5, t.warning), egui::StrokeKind::Outside);
    solidcraft_ui_kit::attention_mark(ui.painter(), control, None);
    #[cfg(test)]
    DRAWN.with(|d| d.set(Some(label_of(ui.ctx()))));
}

#[cfg(test)]
thread_local! {
    static DRAWN: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn label_of(ctx: &Context) -> &'static str {
    read(ctx).map_or("", |m| m.label)
}

/// The row that drew the mark since the last call, for the tests.
#[cfg(test)]
pub fn drawn() -> Option<&'static str> {
    DRAWN.with(std::cell::Cell::take)
}

/// The number of marks (0 or 1); for the leak pin.
#[cfg(test)]
pub fn count(ctx: &Context) -> usize {
    usize::from(read(ctx).is_some())
}
