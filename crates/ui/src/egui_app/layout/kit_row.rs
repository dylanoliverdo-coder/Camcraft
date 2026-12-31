//! #5962 slice 1: the form seam's rows on SolidCraft's kit row. The kit
//! lays out and paints each row's label, the label's hover text and the
//! row's height (`solidcraft_ui_kit::sized_row`). The seam keeps what its
//! pages rely on: a label column that grows with the pane, a `hint` given
//! after its row, a row whose controls need more than one line, and one
//! accessible name per control: the `labelled_by` relation to the row's
//! label (#1119), in place of the copy of the row's text the kit gives.
//! Provenance: our own adapter over SolidCraft's public kit layout API
//! (MIT OR Apache-2.0 at the pinned rev; decision 655).

use std::collections::HashMap;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Id, Rect, Ui};
use solidcraft_ui_kit as kit;

/// The narrowest label column a seam row gives when the pane has room:
/// the kit's widest label column (1.6 x the `form_label_width` token).
pub fn label_floor() -> f32 {
    solidcraft_theme::Tokens::get().form_label_width * 1.6
}

/// The kit's gutter between the label column and the control column of a
/// form with a fixed label column (`space_14`).
pub fn label_gap() -> f32 {
    solidcraft_theme::Tokens::get().space_14
}

/// The label column of a seam row `available` wide: half the row, at
/// least [`label_floor`], and never so wide that a `ctrl_w` control loses
/// its room.
pub fn label_width(available: f32, ctrl_w: f32) -> f32 {
    let room = (available - label_gap() - ctrl_w).max(0.0);
    (available * 0.5).max(label_floor()).min(room)
}

/// What one row remembers from one frame to the next: the help a `hint`
/// gave after it, and the height its controls needed past one line.
#[derive(Clone)]
struct Entry {
    seen: u64,
    /// The hints given after the row, in order, and the frame and count
    /// of the last frame that gave them.
    hints: Vec<Arc<str>>,
    hint_frame: u64,
    hint_n: usize,
    tall: f32,
    /// How often the row grew while it stayed on screen: a control that
    /// fills whatever height it gets stops growing after [`MAX_GROWTH`].
    grown: u8,
    /// The row's own help and the hints given after it, as one hover
    /// text, with the hash of the texts it was made from.
    joined: Option<(u64, Arc<str>)>,
}

impl Entry {
    fn new(frame: u64) -> Self {
        Self { seen: frame, hints: Vec::new(), hint_frame: 0, hint_n: 0, tall: 0.0, grown: 0, joined: None }
    }
}

/// The hash of a row's help and its later hints (no copy of any).
fn texts_hash(tip: Option<&str>, hints: &[Arc<str>]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    tip.hash(&mut h);
    for k in hints {
        k.hash(&mut h);
    }
    h.finish()
}

/// The most times one row grows while it stays on screen.
const MAX_GROWTH: u8 = 2;

/// The rows' memory. Only a row with a hint or a tall control has an
/// entry, and an entry no row touched in the last frame goes at the next
/// frame's first look, so the book holds at most the rows on screen.
#[derive(Clone, Default)]
struct Book {
    frame: u64,
    rows: HashMap<Id, Entry>,
    /// The pass the counts are for, and how many rows of each label each
    /// ui drew so far in that pass (the n of a row's key).
    count_pass: u64,
    counts: HashMap<Id, u32>,
}

fn book_id() -> Id {
    Id::unique("camcraft.form.row_book")
}

fn last_row_id() -> Id {
    Id::unique("camcraft.form.last_row")
}

fn with_book<R>(ui: &Ui, f: impl FnOnce(&mut Book, u64) -> R) -> R {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|d| {
        let book = d.get_temp_mut_or_default::<Book>(book_id());
        if book.frame != frame {
            book.rows.retain(|_, e| e.seen.saturating_add(1) >= frame);
            book.frame = frame;
        }
        f(book, frame)
    })
}

#[cfg(test)]
thread_local! {
    /// How often this thread handed the kit a hover text (the per-frame pin).
    pub(super) static TIPS_HANDED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The key of a row labelled `label` drawn now in `ui`: the ui, the label
/// and the count of earlier rows of that label in the ui this pass.
fn row_key(ui: &Ui, label: &str) -> Id {
    let base = ui.scope_id().with(("camcraft.form.row", label));
    let pass = ui.ctx().cumulative_pass_nr();
    let n = with_book(ui, |b, _| {
        if b.count_pass != pass {
            b.count_pass = pass;
            b.counts.clear();
        }
        let n = b.counts.entry(base).or_insert(0);
        let this = *n;
        *n = n.saturating_add(1);
        this
    });
    base.with(n)
}

/// The height and growth count of the one row the book holds (the growth
/// pin), if it holds exactly one.
#[cfg(test)]
pub(super) fn book_growth(ctx: &egui::Context) -> Option<(f32, u8)> {
    ctx.data_mut(|d| {
        let rows = &d.get_temp_mut_or_default::<Book>(book_id()).rows;
        (rows.len() == 1).then(|| rows.values().next().map(|e| (e.tall, e.grown))).flatten()
    })
}

/// How many rows the book holds now (the leak pin).
#[cfg(test)]
pub(super) fn book_len(ctx: &egui::Context) -> usize {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Book>(book_id()).rows.len())
}

/// The hints the book holds now (the per-frame pin: a hint that does not
/// change is not copied again).
#[cfg(test)]
pub(super) fn book_hints(ctx: &egui::Context) -> Vec<Arc<str>> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Book>(book_id()).rows.values().flat_map(|e| e.hints.iter().cloned()).collect())
}

/// One seam row on the kit's row: `label` in a label column `label_w`
/// wide, `tip` and the help a [`hint_last_row`] gave last frame (either,
/// or both as one text) as the label's hover text, and `add`'s controls in the control column, left
/// to right, with the seam's fields filling it (`kit_fill`, #5962 slice 2).
/// Gives `add`'s answer and the control column's rect.
pub(super) fn row<R>(ui: &mut Ui, label: &str, label_w: f32, tip: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    // The number field that this row holds names itself by it (`fields_numeric`).
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("row_label"), label.to_owned()));
    // This row keeps to the visible pane, also when a wider row widened the page.
    let room = super::pane_cut(ui);
    ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| row_in(ui, label, label_w, tip, add)).inner
}

fn row_in<R>(ui: &mut Ui, label: &str, label_w: f32, tip: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    // The row's key: its ui, its label and how many rows of that label the
    // ui drew before it in this pass. Two rows with one label keep their own
    // hints and height, and a widget added or removed above keeps the key
    // (#6472 pre-review).
    let key = row_key(ui, label);
    let tip = tip.filter(|t| !t.is_empty());
    let (kept, tall, grown) = with_book(ui, |b, frame| match b.rows.get_mut(&key) {
        Some(e) => {
            e.seen = frame;
            // A row with its own help and hints after it shows them all,
            // as the label showed all its tooltips before (#5962). The
            // joined text is made again only when one of the texts changes.
            // The hints of the last frame that gave any, while that was this
            // frame or the one before.
            let hints: &[Arc<str>] = if e.hint_frame.saturating_add(1) >= frame { e.hints.get(..e.hint_n).unwrap_or(&[]) } else { &[] };
            let shown = match (tip, hints) {
                (_, []) => None,
                (None, [one]) => Some(one.clone()),
                (tip, hints) => {
                    let hash = texts_hash(tip, hints);
                    match &e.joined {
                        Some((h, text)) if *h == hash => Some(text.clone()),
                        _ => {
                            let parts: Vec<&str> = tip.into_iter().chain(hints.iter().map(|k| &**k)).collect();
                            let text: Arc<str> = Arc::from(parts.join("\n\n"));
                            e.joined = Some((hash, text.clone()));
                            Some(text)
                        }
                    }
                }
            };
            (shown, e.tall, e.grown)
        }
        None => (None, 0.0, 0),
    });
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|d| d.insert_temp(last_row_id(), (frame, key)));
    let start = layer_len(ui);
    let line = kit::row_height();
    let height = line.max(tall);
    // The kit copies the hover text each time it gets one, so it gets one
    // only while the pointer is on the row (the tooltip needs it) or while
    // AccessKit reads the tree (the label's description needs it).
    // The row's rect is known before it draws only in a top-down ui (every
    // seam page); in any other layout the row hands the text every frame.
    let top_down = ui.layout().main_dir() == egui::Direction::TopDown;
    let row_rect = Rect::from_min_size(ui.cursor().min, egui::vec2(kit::dimension(ui.available_width()), height));
    let wanted = start.is_some() || !top_down || ui.rect_contains_pointer(row_rect);
    let tip = kept.as_deref().or(tip).filter(|_| wanted);
    let (out, control, used) = kit::settings_form(ui, label_w, |ui| {
        let draw = |ui: &mut Ui| {
            kit::sized_row(ui, label, height, |ui| {
                let control = ui.max_rect();
                let r = super::row_name::kit_row_controls(ui, |ui| super::kit_fill::controls(ui, key, add));
                (r.inner, control, r.response.rect.height())
            })
        };
        match tip {
            Some(t) => {
                #[cfg(test)]
                TIPS_HANDED.with(|n| n.set(n.get().saturating_add(1)));
                kit::with_row_label_tooltip(ui, t, draw)
            }
            // The same one scope as the tip's wrapper, so the controls keep
            // their ids (and a focus) in a frame with or without a tip (#6443).
            None => ui.scope_builder(egui::UiBuilder::new(), draw).inner,
        }
    });
    if let Some(start) = start {
        link_names(ui, start, label, control);
    }
    // A control taller than one line (a notes field) gets a row that holds
    // it: the kit row clips its controls to its height, so the height is
    // kept for the next frame (one frame clips it; a discarded pass would
    // hand this frame's clicks to the controls a second time). A control that
    // fills the height it gets grows at most MAX_GROWTH times. The row
    // centres its controls in its whole height, so the measure never drops
    // under that height: a tall row keeps it while it stays on screen, and
    // goes back to the kit's height when it leaves the screen for a frame.
    if used > height + 0.5 && grown < MAX_GROWTH {
        with_book(ui, |b, frame| {
            let e = b.rows.entry(key).or_insert(Entry::new(frame));
            e.seen = frame;
            e.tall = used;
            e.grown = e.grown.saturating_add(1);
        });
        ui.ctx().request_repaint();
    }
    (out, control)
}

/// The most widgets of one row that [`link_names`] looks at.
const MAX_ROW_WIDGETS: usize = 32;

/// How many widgets `ui`'s layer holds now, while a screen reader (or a
/// test) reads the AccessKit tree; `None` when nothing reads it.
fn layer_len(ui: &Ui) -> Option<usize> {
    let layer = ui.layer_id();
    ui.ctx().viewport(|v| {
        let pass = &v.this_pass;
        pass.accesskit_state.as_ref()?;
        Some(pass.widgets.layers().find(|(l, _)| **l == layer).map_or(0, |(_, rows)| rows.len()))
    })
}

/// One name for each control of the row just drawn (#1119, #5962): a
/// control the kit or [`super::name_by_row`] named with the row's text is
/// `labelled_by` the row's label node instead, as the seam's rows named
/// their controls before the kit drew them. A screen reader reads one name,
/// and a query by the name finds the control, not also its label.
fn link_names(ui: &Ui, start: usize, label: &str, control: Rect) {
    let layer = ui.layer_id();
    let mut found = [(Id::NULL, Rect::NOTHING); MAX_ROW_WIDGETS];
    let n = ui.ctx().viewport(|v| {
        let Some((_, rows)) = v.this_pass.widgets.layers().find(|(l, _)| **l == layer) else {
            return 0;
        };
        let mut n = 0;
        for (slot, w) in found.iter_mut().zip(rows.iter().skip(start)) {
            *slot = (w.id, w.rect);
            n += 1;
        }
        n
    });
    let ctx = ui.ctx();
    let is_label = |id: Id| ctx.has_accesskit_node(id) && ctx.accesskit_node_builder(id, |b| b.role() == Role::Label).unwrap_or(false);
    let Some(caption) = found[..n].iter().find(|(id, r)| r.right() <= control.left() + 0.5 && is_label(*id)).map(|f| f.0) else {
        return;
    };
    let name = solidcraft_ui_text::tr_label(label);
    for (id, r) in &found[..n] {
        if *id == caption || !control.intersects(*r) || !ctx.has_accesskit_node(*id) {
            continue;
        }
        ctx.accesskit_node_builder(*id, |b| {
            if b.label() == Some(name) {
                b.clear_label();
                b.push_labelled_by(caption.accesskit_id());
            }
        });
    }
}

/// The rows drawn so far this frame take no more help: a note that follows
/// stands on the page ([`super::hint`] draws it) and not in the hover of a
/// row that it does not speak of.
pub fn end_rows(ui: &Ui) {
    ui.ctx().data_mut(|d| d.remove::<(u64, Id)>(last_row_id()));
}

/// Give `help` to the row drawn last this frame, as its label's hover
/// text from the next frame on (a tooltip shows on hover, which draws a
/// frame). False when no row was drawn yet this frame.
pub(super) fn hint_last_row(ui: &Ui, help: &str) -> bool {
    let frame = ui.ctx().cumulative_frame_nr();
    if help.is_empty() {
        // An empty hint opens no tooltip and keeps no entry.
        return true;
    }
    let last: Option<(u64, Id)> = ui.ctx().data(|d| d.get_temp(last_row_id()));
    let Some((_, key)) = last.filter(|l| l.0 == frame) else {
        return false;
    };
    with_book(ui, |b, frame| {
        let e = b.rows.entry(key).or_insert(Entry::new(frame));
        e.seen = frame;
        if e.hint_frame != frame {
            e.hint_frame = frame;
            e.hint_n = 0;
        }
        // The n-th hint of this frame: copied only when it is not the n-th
        // hint of the last frame.
        let n = e.hint_n;
        match e.hints.get_mut(n) {
            Some(text) if &**text == help => {}
            Some(text) => *text = Arc::from(help),
            None => e.hints.push(Arc::from(help)),
        }
        e.hint_n = n.saturating_add(1);
    });
    true
}

#[cfg(test)]
#[path = "kit_row_tests.rs"]
mod tests;
