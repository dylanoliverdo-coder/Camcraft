//! #5392: the searchable counterpart of `fields::combo` (a filter field at
//! the top of the open list). Provenance: our own form helper over
//! `layout::searchable_combo`; no vendor material consulted.

use egui::Ui;

use super::layout::CTRL_W;

/// `combo` with a search field in its open list (type to filter, arrows,
/// Enter, Escape). Use it for long lists.
pub(crate) fn search_combo(ui: &mut Ui, id: &str, idx: &mut usize, names: &[&str]) -> egui::Response {
    let before = *idx;
    let items: Vec<super::layout::SearchItem> = names.iter().enumerate().map(|(i, n)| super::layout::SearchItem::new(*n, i == *idx)).collect();
    let shown = names.get(*idx).or(names.last()).copied().unwrap_or("");
    let (mut r, pick) = super::layout::searchable_combo(ui, id, shown, CTRL_W, &items);
    if let Some(p) = pick {
        *idx = p;
    }
    if *idx != before {
        r.mark_changed();
    }
    super::layout::name_by_row(ui, r)
}

/// Same, for owned name lists (tool/source lists built per frame).
pub(crate) fn search_combo_owned(ui: &mut Ui, id: &str, idx: &mut usize, names: &[String]) -> egui::Response {
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    search_combo(ui, id, idx, &refs)
}
