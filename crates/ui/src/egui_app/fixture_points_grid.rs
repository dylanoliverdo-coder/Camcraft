//! #5960: the point rows of the fixture profile editors - the spun
//! half-profile (z, r, bulge) and the extruded closed profile (u, v,
//! bulge) of "Add profile / DXF fixture..." and of a placed profile
//! fixture's row - on the SolidCraft kit `Grid`. A row is one vertex: its
//! number, two length cells in the unit in use, a bulge cell (a plain
//! number) and a remove button. One grid gesture (a commit, a paste, a
//! fill) comes back as one list of edits that changes the draft as one
//! whole. Text that is not a finite number is refused by the cell's name
//! before it reaches the draft; `FixtureProfile::check` still refuses a
//! degenerate profile at Insert and Apply. The range is main's: any
//! finite number. Provenance: our own glue over the SolidCraft kit's
//! grid, after `tool_points_grid.rs`; no HSMWorks material involved.

use std::borrow::Cow;

use egui::{Context, Ui};
use solidcraft_ui_kit::{CellKind, Edit, Grid, GridColumn, GridSource, RowRef, bin_button};

use camcraft_app::fixture_profile::{ProfilePoint, SpunPoint};
use camcraft_app::units::Unit;

use crate::egui_app::error_text::error_text;
use crate::egui_app::tool_profile_page::points::{parse, shown};

const A: usize = 1;
const B: usize = 2;
const BULGE: usize = 3;
const ACTIONS: usize = 4;
/// The widest the table gets; it fills the width it is given up to this.
const WIDTH: f32 = 420.0;
/// The point number column: two digits and the cell's insets.
const NUMBER_W: f32 = 28.0;
/// The bulge column's head.
pub(crate) const BULGE_HEAD: &str = "Bulge";

/// One vertex of a fixture profile: two lengths and a bulge.
pub(crate) trait Vertex: Copy + PartialEq {
    /// The heads of the two length columns, and their names in a refusal.
    const HEADS: [&'static str; 2];
    const WHATS: [&'static str; 2];
    /// The least number of vertices that a profile keeps.
    const MIN: usize;
    fn get(&self, i: usize) -> f64;
    fn put(&mut self, i: usize, v: f64);
}

impl Vertex for SpunPoint {
    const HEADS: [&'static str; 2] = ["Z", "R"];
    const WHATS: [&'static str; 2] = ["z", "r"];
    const MIN: usize = 2;
    fn get(&self, i: usize) -> f64 {
        [self.z, self.r, self.bulge][i.min(2)]
    }
    fn put(&mut self, i: usize, v: f64) {
        match i {
            0 => self.z = v,
            1 => self.r = v,
            _ => self.bulge = v,
        }
    }
}

impl Vertex for ProfilePoint {
    const HEADS: [&'static str; 2] = ["U", "V"];
    const WHATS: [&'static str; 2] = ["u", "v"];
    const MIN: usize = 3;
    fn get(&self, i: usize) -> f64 {
        [self.u, self.v, self.bulge][i.min(2)]
    }
    fn put(&mut self, i: usize, v: f64) {
        match i {
            0 => self.u = v,
            1 => self.v = v,
            _ => self.bulge = v,
        }
    }
}

#[path = "fixture_points_registry.rs"]
mod registry;
#[cfg(test)]
pub(crate) use registry::{DRAFT_REWRITES, ID_BUILDS, registry_len};
pub(crate) use registry::{refused, row_id, state};
use registry::{seen, set_refused};

/// A draft replaced outside the grid (a DXF load, a kind switch, Reset,
/// undo or redo, a derive) drops the open edit and the refusal of the
/// old draft: an open "Point k" cell never lands its text on the new
/// draft's point k, and an old reason never blocks Insert or Apply.
fn follow<P: Vertex>(ctx: &Context, id: &str, pts: &[P]) {
    if seen(ctx, id, pts) {
        forget(ctx, id);
    }
}

/// The row of point `k` (from 1): its key and the name of its row.
pub(crate) fn row_key(k: usize) -> String {
    format!("Point {k}")
}

/// The accessible name of point `k`'s remove button.
pub(crate) fn remove_label(k: usize) -> String {
    format!("Remove point {k}")
}

/// A bulge as a cell shows it: up to four decimals.
fn shown_plain(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    let s = if s == "-0" { "0" } else { s };
    s.to_owned()
}

/// The bulge typed into point `k`'s cell, or why it is refused.
fn parse_plain(k: usize, text: &str) -> Result<f64, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err(format!("Point {k} bulge needs a value"));
    }
    match t.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        Ok(_) => Err(format!("Point {k} bulge must be a finite number, not {t}")),
        Err(_) => Err(format!("Point {k} bulge: \"{t}\" is not a number")),
    }
}

/// The draft's vertices as grid rows. It only reads them; a press of a
/// remove button is noted for the caller.
struct Rows<'a, P: Vertex> {
    pts: &'a [P],
    u: Unit,
    can_remove: bool,
    ctl: f32,
    remove: Option<usize>,
}

impl<P: Vertex> GridSource for Rows<'_, P> {
    fn columns(&self) -> Vec<GridColumn> {
        let number = |key: &str, head: &str, unit: String| GridColumn::new(key, head, 2.0, CellKind::Number { unit }).flex().edit_on_click();
        vec![
            GridColumn::new("point", "#", 0.0, CellKind::ReadOnly).min_content_width(NUMBER_W),
            number("a", P::HEADS[0], self.u.suffix().to_owned()),
            number("b", P::HEADS[1], self.u.suffix().to_owned()),
            number("bulge", BULGE_HEAD, String::new()),
            GridColumn::new("actions", "Remove", 0.0, CellKind::Custom).icon_only().min_content_width(self.ctl),
        ]
    }

    fn row_count(&self) -> usize {
        self.pts.len()
    }

    fn row_key(&self, row: usize) -> Cow<'_, str> {
        Cow::Owned(row_key(row + 1))
    }

    fn text(&self, row: usize, col: usize) -> Cow<'_, str> {
        let Some(p) = self.pts.get(row) else {
            return Cow::Borrowed("");
        };
        match col {
            0 => Cow::Owned((row + 1).to_string()),
            A => Cow::Owned(shown(p.get(0), self.u)),
            B => Cow::Owned(shown(p.get(1), self.u)),
            BULGE => Cow::Owned(shown_plain(p.get(2))),
            _ => Cow::Borrowed(""),
        }
    }

    fn set_cell(&mut self, row: usize, col: usize, text: &str) -> Result<(), String> {
        read(row + 1, col, text, self.u, P::WHATS).map(|_| ())
    }

    fn draw(&mut self, ui: &mut Ui, row: usize, col: usize) -> Option<egui::Response> {
        if col != ACTIONS {
            return None;
        }
        // A profile keeps its least number of vertices: the bin is greyed.
        let r = ui.add_enabled_ui(self.can_remove, |ui| bin_button(ui, &remove_label(row + 1))).inner;
        if self.can_remove && r.clicked() {
            self.remove = Some(row);
        }
        Some(r)
    }
}

/// The value typed into column `col` of point `k`, or why it is refused.
fn read(k: usize, col: usize, text: &str, u: Unit, whats: [&str; 2]) -> Result<f64, String> {
    match col {
        A => parse(k, whats[0], text, u),
        B => parse(k, whats[1], text, u),
        BULGE => parse_plain(k, text),
        _ => Err(format!("Point {k} cannot change here")),
    }
}

/// Apply one gesture's edits to the points, all or none: the first
/// refusal names the cell and nothing changes. Text that reads as the
/// value the cell shows keeps the exact value (a commit that changed
/// nothing does not round the point).
fn apply<P: Vertex>(pts: &mut [P], edits: &[Edit], u: Unit) -> Result<(), String> {
    let mut next = pts.to_vec();
    for e in edits {
        let RowRef::Existing(key) = e.row() else {
            return Err("a profile takes new points from \"Add point\" only".to_owned());
        };
        let Some(i) = (1..=next.len()).find(|k| row_key(*k) == *key).map(|k| k - 1) else {
            return Err(format!("{key} is gone"));
        };
        let v = read(i + 1, e.col(), e.text(), u, P::WHATS)?;
        let slot = e.col() - A;
        let cur = next[i].get(slot);
        let shown_now = if e.col() == BULGE { shown_plain(cur) } else { shown(cur, u) };
        if read(i + 1, e.col(), &shown_now, u, P::WHATS) != Ok(v) {
            next[i].put(slot, v);
        }
    }
    pts.copy_from_slice(&next);
    Ok(())
}

/// Forget grid `id`'s view state and refusal (a point comes or goes).
pub(crate) fn forget(ctx: &Context, id: &str) {
    Grid::forget(ctx, state(id));
    set_refused(ctx, id, None);
}

/// Draw `pts` as grid `id` and apply what the user did to them (the
/// draft; no command): an edit, or the remove button of a row.
pub(crate) fn show<P: Vertex>(ui: &mut Ui, id: &str, pts: &mut Vec<P>, u: Unit) {
    let ctx = ui.ctx().clone();
    // The bin is a kit glyph; the install is process-wide and runs once.
    crate::egui_app::icons::ensure_kit_icons();
    follow(&ctx, id, pts);
    let ctl = ui.spacing().interact_size.y + ui.spacing().item_spacing.x;
    let mut src = Rows { pts: &*pts, u, can_remove: pts.len() > P::MIN, ctl, remove: None };
    let width = ui.available_width().min(WIDTH);
    let out = ui
        .allocate_ui(egui::vec2(width, 0.0), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(note(u)).weak()).wrap());
            if let Some(why) = refused(&ctx, id) {
                error_text(ui, ui.visuals().error_fg_color, &why);
            }
            // The page or the dialog scrolls, not the table.
            Grid::new(id).state(state(id)).compact().show(ui, &mut src)
        })
        .inner;
    let remove = src.remove;
    if let Some(why) = out.refused {
        set_refused(&ctx, id, Some(why));
    }
    if out.cancelled.is_some() {
        set_refused(&ctx, id, None);
    }
    if !out.edits.is_empty() {
        match apply(pts, &out.edits, u) {
            Ok(()) => {
                set_refused(&ctx, id, None);
                seen(&ctx, id, pts);
            }
            Err(why) => {
                Grid::refuse(&ctx, state(id), &why);
                set_refused(&ctx, id, Some(why));
            }
        }
    }
    if let Some(i) = remove.filter(|i| *i < pts.len()) {
        pts.remove(i);
        forget(&ctx, id);
        seen(&ctx, id, pts);
    }
}

/// Before Insert or Apply: land a value still being typed in grid `id`,
/// as Enter would, or say why it is refused; a refusal not put right yet
/// refuses too, by the cell's name.
pub(crate) fn settle<P: Vertex>(ctx: &Context, id: &str, pts: &mut [P], u: Unit) -> Result<(), String> {
    // A draft replaced since the grid last drew it drops the old edit
    // and its refusal (`follow`): neither is this draft's.
    follow(ctx, id, pts);
    if let Some((row, col, text)) = Grid::editing(ctx, state(id)) {
        apply(pts, &[Edit::Set { row: RowRef::Existing(row), col, text }], u)?;
        seen(ctx, id, pts);
        forget(ctx, id);
    }
    refused(ctx, id).map_or(Ok(()), Err)
}

/// Open point `k`'s `col` cell (1 first length, 2 second, 3 bulge) of
/// grid `id` for typing (tests: a user's double-click).
#[cfg(test)]
pub(crate) fn open_cell(ctx: &Context, id: &str, k: usize, col: usize, text: String) {
    Grid::edit(ctx, state(id), &row_key(k), k.saturating_sub(1), col, text);
}

/// The unit of a length as the cells show it, for the note over a table.
pub(crate) fn note(u: Unit) -> &'static str {
    match u {
        Unit::Millimeters => "in mm; the bulge has no unit (0 is a line)",
        Unit::Inches => "in in; the bulge has no unit (0 is a line)",
    }
}

#[cfg(test)]
#[path = "fixture_points_grid_tests.rs"]
mod tests;
