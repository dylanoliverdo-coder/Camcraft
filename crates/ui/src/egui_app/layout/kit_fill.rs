//! #5962 slice 2: the seam's fields fill the control column of a kit row,
//! as the kit's own fields fill theirs. The row lays its controls left to
//! right, in the order the page draws them (the kit's order, and the Tab
//! order). A field takes the room that is left in the column. A row whose
//! fields have other controls after them (or a second field) keeps its
//! fields at their own width: that is known only after the row drew, so
//! such a row is kept for the next frame.
//! Provenance: our own adapter over egui's documented layout API and the
//! kit's row (MIT OR Apache-2.0 at the pinned rev; decision 655).

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::LazyLock;

use egui::{Align, Id, InnerResponse, Layout, Ui};

/// The narrowest a filling field gets: room for a short number and its
/// unit (the kit number field needs about 61 pt for "25.0 mm").
pub const FIELD_MIN_W: f32 = 64.0;

/// The rows whose fields had other controls (or a second field) after
/// them, and the frame each was last drawn. A row not drawn in the last
/// frame goes at the next frame's first look (the first kit row drawn), so
/// the book holds at most those rows of one frame.
#[derive(Clone, Default)]
struct Book {
    frame: u64,
    rows: HashMap<Id, u64>,
}

/// The row whose controls draw now: whether its fields fill, how many
/// fields it drew, and where the last one ended.
#[derive(Clone, Copy)]
struct Open {
    fill: bool,
    fields: u8,
    field_end: f32,
}

static BOOK_ID: LazyLock<Id> = LazyLock::new(|| Id::unique("camcraft.form.fill_book"));

thread_local! {
    /// The open row. The ui draws on one thread; a plain cell keeps the
    /// per-row state off the heap (egui's temp memory boxes each insert).
    static OPEN: Cell<Option<Open>> = const { Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// How often a clipped row asked this thread for the next frame.
    pub(super) static REPAINTS: Cell<usize> = const { Cell::new(0) };
    /// How often the book took a row it did not hold (the only insert
    /// that allocates; a still frame takes none).
    pub(super) static NEW_ROWS: Cell<usize> = const { Cell::new(0) };
}

fn with_book<R>(ui: &Ui, f: impl FnOnce(&mut Book, u64) -> R) -> R {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|d| {
        let book = d.get_temp_mut_or_default::<Book>(*BOOK_ID);
        if book.frame != frame {
            book.rows.retain(|_, seen| seen.saturating_add(1) >= frame);
            book.frame = frame;
        }
        f(book, frame)
    })
}

/// Draw `add` as the controls of the kit row `key`, left to right in the
/// control column, with the seam's fields filling the room left.
pub(super) fn controls<R>(ui: &mut Ui, key: Id, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let column = ui.available_width();
    let fill = !with_book(ui, |b, _| b.rows.contains_key(&key));
    let outer = OPEN.replace(Some(Open { fill, fields: 0, field_end: 0.0 }));
    let r = ui.with_layout(Layout::left_to_right(Align::Center), add);
    let done = OPEN.replace(outer);
    let Some(done) = done.filter(|d| d.fields > 0) else {
        return r;
    };
    // Controls after the row's last field, or a second field: its fields
    // keep their own width.
    if r.response.rect.right() > done.field_end + 0.5 || done.fields > 1 {
        let new = with_book(ui, |b, frame| match b.rows.get_mut(&key) {
            Some(seen) => {
                *seen = frame;
                false
            }
            None => {
                #[cfg(test)]
                NEW_ROWS.with(|n| n.set(n.get().saturating_add(1)));
                b.rows.insert(key, frame);
                true
            }
        });
        // A row that ran past the column draws again at once.
        if new && r.response.rect.width() > column + 0.5 {
            #[cfg(test)]
            REPAINTS.with(|n| n.set(n.get().saturating_add(1)));
            ui.ctx().request_repaint();
        }
    }
    r
}

/// The width of a seam field drawn now: in a kit row, the room left in
/// the control column (at least [`FIELD_MIN_W`]), or `fallback` (never more
/// than the room left) when other controls follow the row's fields; outside
/// a kit row, `fallback`.
pub fn field_width(ui: &Ui, fallback: f32) -> f32 {
    let Some(mut o) = OPEN.get() else {
        return fallback;
    };
    let room = ui.available_width();
    let w = if o.fill { room.max(FIELD_MIN_W) } else { fallback.min(room).max(FIELD_MIN_W) };
    o.fields = o.fields.saturating_add(1);
    o.field_end = ui.cursor().left() + w;
    OPEN.set(Some(o));
    w
}

/// A dropdown in a card fills the column as a field does. The kit's own margins
/// set where it ends, so the row takes the end that was drawn.
pub fn dropdown<R>(ui: &mut Ui, fallback: f32, add: impl FnOnce(&mut Ui, f32) -> R) -> R {
    if !super::card::fills(ui) {
        return add(ui, fallback);
    }
    let width = field_width(ui, fallback);
    let r = add(ui, width);
    if let Some(mut o) = OPEN.get() {
        o.field_end = o.field_end.max(ui.min_rect().right());
        OPEN.set(Some(o));
    }
    r
}

/// How many rows the book holds now (the leak pin, and the page walk:
/// no page row has controls after a field).
#[cfg(test)]
pub(crate) fn book_len(ctx: &egui::Context) -> usize {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Book>(*BOOK_ID).rows.len())
}

#[cfg(test)]
#[path = "kit_fill_tests.rs"]
mod tests;
