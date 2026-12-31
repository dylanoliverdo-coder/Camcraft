//! The number fields whose text was no number, for the words "not applied, the
//! text is no number" of a Save or of a leave. Each belongs to the thing that
//! its field edits (`fields::owner`), so it is not said of another operation,
//! tool or document. Esc in the field and "Discard edits" take it back.
//! Provenance: our own rule; no vendor material.

use egui::{Context, Id, Ui};

/// More than any page can show; the oldest go first, so that the list does not
/// grow with the pages that were left.
const KEPT: usize = 32;

#[derive(Clone)]
struct Refused {
    field: Id,
    owner: String,
    label: String,
    /// The pass that drew the field last.
    pass: u64,
    /// A leave of the page said it.
    said: bool,
}

fn key() -> Id {
    Id::unique("numeric-refused-rows")
}

fn change(ctx: &Context, how: impl FnOnce(&mut Vec<Refused>)) {
    ctx.data_mut(|d| {
        let mut all = d.get_temp::<Vec<Refused>>(key()).unwrap_or_default();
        how(&mut all);
        if all.is_empty() {
            d.remove::<Vec<Refused>>(key());
        } else {
            d.insert_temp(key(), all);
        }
    });
}

/// The text edit of `field` ended: with text that is no number, or well.
pub(super) fn ended(ui: &Ui, field: Id, refused: bool) {
    let entry = refused.then(|| Refused {
        field,
        owner: super::owner::id_of(ui),
        label: ui.data(|d| d.get_temp::<String>(Id::unique("row_label"))).unwrap_or_else(|| "A number field".to_owned()),
        pass: ui.ctx().cumulative_pass_nr(),
        said: false,
    });
    change(ui.ctx(), |all| {
        all.retain(|r| r.field != field);
        all.extend(entry);
        if all.len() > KEPT {
            all.remove(0);
        }
    });
}

/// `field` drew, and its refusal stands.
pub(super) fn drew(ui: &Ui, field: Id) {
    let pass = ui.ctx().cumulative_pass_nr();
    change(ui.ctx(), |all| {
        if let Some(r) = all.iter_mut().find(|r| r.field == field) {
            r.pass = pass;
        }
    });
}

/// The row to name while the page `page` is open: the last one of the page, a
/// folded group of it included, or of a window that is on the screen.
pub(in crate::egui_app) fn label(ctx: &Context, page: &str) -> Option<String> {
    let pass = ctx.cumulative_pass_nr();
    let all = ctx.data(|d| d.get_temp::<Vec<Refused>>(key()))?;
    all.iter().rev().find(|r| super::owner::within(&r.owner, page) || pass <= r.pass + 1).map(|r| r.label.clone())
}

/// Something ran beside a refused text of `page`, or the user left the page: the
/// row to name in the status line. A refusal is said one time.
pub(in crate::egui_app) fn say_once(ctx: &Context, page: &str) -> Option<String> {
    let mut label = None;
    change(ctx, |all| {
        for r in all.iter_mut().filter(|r| !r.said && super::owner::within(&r.owner, page)) {
            r.said = true;
            label = Some(r.label.clone());
        }
    });
    label
}

/// The edits of `page` were discarded: its fields show what is stored, and
/// nothing of them is refused any more.
pub(in crate::egui_app) fn discard(ctx: &Context, page: &str) {
    let mut gone = Vec::new();
    change(ctx, |all| {
        all.retain(|r| {
            let of_page = super::owner::within(&r.owner, page);
            if of_page {
                gone.push(r.field);
            }
            !of_page
        });
    });
    ctx.data_mut(|d| gone.iter().for_each(|field| d.remove::<bool>(super::numeric::refusal_key(*field))));
}

/// A refusal of the field `field`, for the test of the list's length.
#[cfg(test)]
pub(in crate::egui_app) fn ended_for_test(ui: &Ui, field: Id) {
    ended(ui, field, true);
}

#[cfg(test)]
pub(in crate::egui_app) fn count_for_test(ctx: &Context) -> usize {
    ctx.data(|d| d.get_temp::<Vec<Refused>>(key())).map_or(0, |all| all.len())
}
