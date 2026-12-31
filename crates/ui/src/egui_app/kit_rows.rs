//! #5960: a read-only list of rows on the SolidCraft kit table
//! (`table_fitted`): one head row, optional folding sections (the kit's
//! `Table::group`) and one kit row for each record. A row is picked by a
//! click on the row or on one of its cells, or by Enter or Space on the
//! focused row; the caller gets the picked row's id and decides what it
//! does (view state or a command). Nothing here edits a value, so the
//! kit `Grid` gestures (range select, paste, fill) stay off.
//! Used by the Post dialog's Operations tab and the tool library's
//! holder and component lists.
//! Provenance: our own glue over the SolidCraft kit's table; no HSMWorks
//! material involved.

use egui::Ui;
use solidcraft_ui_kit::{Column, Text, table_fitted};

use super::kit_table::{Face, cell_width, revealed};

/// One record: its cells in head order (the first cell is its name) and
/// the id the caller gets back when the row is picked.
pub(crate) struct Row {
    pub id: String,
    pub cells: Vec<String>,
}

/// A run of rows under a folding heading. An empty `label` draws the rows
/// with no heading.
pub(crate) struct Section {
    pub key: String,
    pub label: String,
    pub rows: Vec<Row>,
}

impl Section {
    /// Rows with no heading.
    pub(crate) fn plain(rows: Vec<Row>) -> Self {
        Self { key: String::new(), label: String::new(), rows }
    }
}

/// What the rows look like and say.
pub(crate) struct Spec<'a> {
    /// The kit table id (also the base of the fold state).
    pub id: &'a str,
    pub heads: &'a [&'a str],
    /// The row whose id this is draws as selected.
    pub selected: Option<&'a str>,
    /// The hover hint of a name cell.
    pub hint: &'a str,
    /// What the table says when it has no row.
    pub empty: &'a str,
}

/// Draw the sections; give the id of the row the user picked.
pub(crate) fn rows(ui: &mut Ui, spec: &Spec<'_>, sections: &[Section]) -> Option<String> {
    let columns = columns(ui, spec.heads, sections);
    let keys = keys(sections);
    let mut picked = None;
    table_fitted(ui, spec.id, &columns, spec.empty, |ui, table| {
        table.headers(ui, |_, _| false);
        for (s, keys) in sections.iter().zip(&keys) {
            if !s.label.is_empty() {
                let fold = ui.scope_id().with((spec.id, "fold", &s.key));
                let mut open = ui.data_mut(|d| *d.get_temp_mut_or(fold, true));
                if table.group(ui, &s.key, &s.label, s.rows.len(), &mut open).changed() {
                    ui.data_mut(|d| d.insert_temp(fold, open));
                }
                if !open {
                    continue;
                }
            }
            for (r, key) in s.rows.iter().zip(keys) {
                let mut reveal = false;
                let mut cell_click = false;
                let selected = spec.selected == Some(r.id.as_str());
                let row = table.row(ui, key, selected, |row| {
                    for (i, value) in r.cells.iter().enumerate() {
                        let clicked = row.cell(|ui| {
                            if i == 0 {
                                revealed(ui, &mut reveal, |ui| solidcraft_ui_kit::name_cell_with_hint(ui, value, false, spec.hint)).clicked()
                            } else {
                                solidcraft_ui_kit::text(ui, value, Text::Cell).clicked()
                            }
                        });
                        cell_click |= clicked;
                    }
                });
                // The kit row says "selected" as a button state; the picked
                // row is also the AccessKit selected item, as the old
                // selectable name was.
                ui.ctx().accesskit_node_builder(row.id, |b| b.set_selected(selected));
                if cell_click || row.clicked() {
                    picked = Some(r.id.clone());
                }
                if reveal || row.gained_focus() {
                    table.reveal_row(row.rect);
                }
            }
        }
    });
    picked
}

/// The first column takes the room left; each other column is as wide as
/// its head or its widest cell.
fn columns<'a>(ui: &Ui, heads: &'a [&'a str], sections: &[Section]) -> Vec<Column<'a>> {
    heads
        .iter()
        .enumerate()
        .map(|(i, head)| {
            let texts = sections.iter().flat_map(|s| &s.rows).filter_map(|r| r.cells.get(i)).map(String::as_str);
            let w = cell_width(ui, std::iter::once(*head).chain(texts), Face::Cell);
            if i == 0 { Column::new(head, 2.0).flex().min_content_width(w.min(160.0)) } else { Column::new(head, 0.0).min_content_width(w) }
        })
        .collect()
}

/// The row keys, which are also the rows' AccessKit names: the record's
/// name, or "name (id)" when two shown records share a name, so that no
/// two rows share an egui id.
fn keys(sections: &[Section]) -> Vec<Vec<String>> {
    let name = |r: &Row| r.cells.first().cloned().unwrap_or_default();
    let all: Vec<&Row> = sections.iter().flat_map(|s| &s.rows).collect();
    let key = |r: &Row| {
        let n = name(r);
        if all.iter().filter(|o| name(o) == n).count() > 1 { format!("{n} ({})", r.id) } else { n }
    };
    sections.iter().map(|s| s.rows.iter().map(key).collect()).collect()
}

#[cfg(test)]
#[path = "kit_rows_tests.rs"]
mod tests;
