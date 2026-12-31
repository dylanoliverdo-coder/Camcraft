//! #5960: the point rows of the holder outline editor (#4390) on the
//! SolidCraft kit `Grid`. A row is one outline point: its name, its
//! height and its radius (number cells in mm) and a remove button. One
//! grid gesture (a commit, a paste, a fill) comes back as one list of
//! edits that changes the open draft; "Apply outline" stays the one
//! command. A value that is not a length from 0 to 1000 mm is refused by
//! the cell's name before it reaches the draft (Prime Directive: refuse
//! early and by name), and the refusal shows over the grid.
//! Provenance: our own glue over the SolidCraft kit's grid; no HSMWorks
//! material involved.

use std::borrow::Cow;

use egui::{Context, Id, Ui};
use solidcraft_ui_kit::{CellKind, Edit, Grid, GridColumn, GridSource, RowRef, bin_button};

use camcraft_app::spun::SpunPoint;

/// The grid's id: its cells publish `grid:holder_outline_points:{row}:{column}`.
pub(crate) const GRID: &str = "holder_outline_points";
/// The longest height or radius a point takes, mm (the old input's range).
const MAX_MM: f64 = 1000.0;
const HEIGHT: usize = 1;
const RADIUS: usize = 2;
const REMOVE: usize = 3;

/// The column headings of the two value columns.
pub(crate) const HEIGHT_HEAD: &str = "Height";
pub(crate) const RADIUS_HEAD: &str = "Radius";

/// The grid's view state of component `id`'s editor.
pub(crate) fn state(id: &str) -> Id {
    Id::NULL.with(("holder_outline_grid", id))
}

fn refusal_key(id: &str) -> Id {
    Id::NULL.with(("holder_outline_refused", id))
}

/// The row of point `k` (from 1): its key and the name of its row.
pub(crate) fn row_key(k: usize) -> String {
    format!("Point {k}")
}

/// The tooltip and accessible name of point `k`'s remove button.
pub(crate) fn remove_label(k: usize) -> String {
    format!("Remove point {k}")
}

/// A length as a cell shows it: up to three decimals and the unit.
fn shown(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s} mm")
}

/// The value typed into the `what` cell of point `k`, or why it is refused.
fn parse(k: usize, what: &str, text: &str) -> Result<f64, String> {
    let t = text.trim();
    let t = t.strip_suffix("mm").unwrap_or(t).trim();
    if t.is_empty() {
        return Err(format!("Point {k} {what} needs a value in mm"));
    }
    let v: f64 = t.parse().map_err(|_| format!("Point {k} {what}: \"{}\" is not a length in mm", text.trim()))?;
    if !v.is_finite() || !(0.0..=MAX_MM).contains(&v) {
        return Err(format!("Point {k} {what} must be from 0 to {MAX_MM} mm, not {}", text.trim()));
    }
    Ok(v)
}

/// The draft's points as grid rows. It only reads them; a press of a
/// remove button is noted for the caller.
struct Points<'a> {
    pts: &'a [SpunPoint],
    bin: f32,
    remove: Option<usize>,
}

impl Points<'_> {
    /// Point `i` (from 0) may go: never the first or the last (they
    /// stand on the axis), and never below three points left.
    fn removable(&self, i: usize) -> bool {
        let n = self.pts.len();
        i > 0 && i + 1 < n && n > 3
    }
}

impl GridSource for Points<'_> {
    fn columns(&self) -> Vec<GridColumn> {
        let mm = || CellKind::Number { unit: "mm".to_owned() };
        vec![
            GridColumn::new("point", "Point", 1.0, CellKind::ReadOnly).flex(),
            GridColumn::new("height", HEIGHT_HEAD, 2.0, mm()).flex().edit_on_click(),
            GridColumn::new("radius", RADIUS_HEAD, 2.0, mm()).flex().edit_on_click(),
            GridColumn::new("remove", "Remove", 0.0, CellKind::Custom).icon_only().min_content_width(self.bin),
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
            HEIGHT => Cow::Owned(shown(p.z)),
            RADIUS => Cow::Owned(shown(p.r)),
            _ => Cow::Borrowed(""),
        }
    }

    fn set_cell(&mut self, row: usize, col: usize, text: &str) -> Result<(), String> {
        match col {
            HEIGHT => parse(row + 1, "height", text).map(|_| ()),
            RADIUS => parse(row + 1, "radius", text).map(|_| ()),
            _ => Err(format!("Point {} cannot change here", row + 1)),
        }
    }

    fn draw(&mut self, ui: &mut Ui, row: usize, col: usize) -> Option<egui::Response> {
        if col != REMOVE || !self.removable(row) {
            return None;
        }
        let r = bin_button(ui, &remove_label(row + 1));
        if r.clicked() {
            self.remove = Some(row);
        }
        Some(r)
    }
}

/// Apply one gesture's edits to the points, all or none: the first
/// refusal names the cell and nothing changes.
fn apply(pts: &mut [SpunPoint], edits: &[Edit]) -> Result<(), String> {
    let mut next = pts.to_vec();
    for e in edits {
        let RowRef::Existing(key) = e.row() else {
            return Err("the outline takes new points from Add point only".to_owned());
        };
        let Some(i) = (1..=next.len()).find(|k| row_key(*k) == *key).map(|k| k - 1) else {
            return Err(format!("{key} is gone"));
        };
        match e.col() {
            HEIGHT => next[i].z = parse(i + 1, "height", e.text())?,
            RADIUS => next[i].r = parse(i + 1, "radius", e.text())?,
            _ => return Err(format!("{key} cannot change here")),
        }
    }
    pts.copy_from_slice(&next);
    Ok(())
}

/// The last refusal of the grid of component `id`, shown over the grid
/// until the next accepted edit, an Escape, Add point or a bin press.
pub(crate) fn refused(ctx: &Context, id: &str) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(refusal_key(id)))
}

/// Forget the grid's view state and refusal of component `id` (the
/// editor closes, or a point comes or goes).
pub(crate) fn forget(ctx: &Context, id: &str) {
    Grid::forget(ctx, state(id));
    ctx.data_mut(|d| d.remove::<String>(refusal_key(id)));
}

/// Draw the points of component `id`'s draft as the kit grid and apply
/// what the user did to `pts` (view state; no command). Returns the cell
/// still being typed in, if any: row key, column, text.
pub(crate) fn show(ui: &mut Ui, id: &str, pts: &mut Vec<SpunPoint>) -> Option<(String, usize, String)> {
    let bin = ui.spacing().interact_size.y + ui.spacing().item_spacing.x * 2.0;
    let mut src = Points { pts: pts.as_slice(), bin, remove: None };
    let out = Grid::new(GRID).state(state(id)).compact().show(ui, &mut src);
    let remove = src.remove;
    let ctx = ui.ctx().clone();
    if let Some(why) = out.refused {
        ctx.data_mut(|d| d.insert_temp(refusal_key(id), why));
    }
    if out.cancelled.is_some() {
        ctx.data_mut(|d| d.remove::<String>(refusal_key(id)));
    }
    if !out.edits.is_empty() {
        match apply(pts, &out.edits) {
            Ok(()) => {
                ctx.data_mut(|d| d.remove::<String>(refusal_key(id)));
            }
            Err(why) => {
                Grid::refuse(&ctx, state(id), &why);
                ctx.data_mut(|d| d.insert_temp(refusal_key(id), why));
            }
        }
    }
    if let Some(i) = remove {
        pts.remove(i);
        forget(&ctx, id);
        return None;
    }
    out.editing
}

/// Land the text of a cell still being typed in (Apply pressed before
/// Enter), or why it is refused; the edit closes when it lands.
pub(crate) fn commit_open(ctx: &Context, id: &str, pts: &mut [SpunPoint], (row, col, text): (String, usize, String)) -> Result<(), String> {
    apply(pts, &[Edit::Set { row: RowRef::Existing(row), col, text }])?;
    forget(ctx, id);
    Ok(())
}

/// Open point `k`'s `col` cell (1 height, 2 radius) of component `id`
/// for typing, its text all selected (tests: a user's double-click).
#[cfg(test)]
pub(crate) fn open_cell(ctx: &Context, id: &str, k: usize, col: usize, text: String) {
    Grid::edit(ctx, state(id), &row_key(k), k.saturating_sub(1), col, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_reads_with_or_without_its_unit_and_bad_text_is_refused_by_name() {
        assert_eq!(parse(2, "height", "12.5 mm"), Ok(12.5));
        assert_eq!(parse(2, "height", " 7 "), Ok(7.0));
        assert_eq!(shown(12.5), "12.5 mm");
        assert_eq!(shown(3.0), "3 mm");
        assert_eq!(parse(2, "height", "0"), Ok(0.0), "0 mm is on the range");
        assert_eq!(parse(2, "height", "1000 mm"), Ok(1000.0), "1000 mm is on the range");
        for bad in ["abc", "", "-1", "1001", "-0.001", "1000.001", "NaN", "inf"] {
            let e = parse(2, "radius", bad).err().unwrap_or_default();
            assert!(e.starts_with("Point 2 radius"), "{bad:?} -> {e:?}");
        }
    }

    #[test]
    fn one_gesture_lands_whole_or_not_at_all() {
        let mut pts = vec![SpunPoint::line(0.0, 0.0), SpunPoint::line(0.0, 10.0), SpunPoint::line(40.0, 0.0)];
        let set = |k: usize, col: usize, text: &str| Edit::Set { row: RowRef::Existing(row_key(k)), col, text: text.to_owned() };
        let before = pts.clone();
        let e = apply(&mut pts, &[set(2, RADIUS, "12"), set(3, HEIGHT, "x")]).err().unwrap_or_default();
        assert!(e.starts_with("Point 3 height"), "{e}");
        assert_eq!(pts, before, "a refused paste changes nothing");
        assert_eq!(apply(&mut pts, &[set(2, RADIUS, "12 mm"), set(3, HEIGHT, "45")]), Ok(()));
        assert_eq!((pts[1].r, pts[2].z), (12.0, 45.0));
        let new = Edit::Set { row: RowRef::New(0), col: HEIGHT, text: "1".into() };
        assert!(apply(&mut pts, &[new]).is_err(), "a paste below the last point adds none");
        let gone = apply(&mut pts, &[set(9, HEIGHT, "1")]).err().unwrap_or_default();
        assert_eq!(gone, "Point 9 is gone");
        let named = apply(&mut pts, &[set(2, 0, "1")]).err().unwrap_or_default();
        assert_eq!(named, "Point 2 cannot change here", "the number column takes no edit");
        let mut src = Points { pts: &pts, bin: 0.0, remove: None };
        assert!(src.set_cell(1, 0, "1").is_err() && src.set_cell(1, REMOVE, "1").is_err());
        assert_eq!(pts.len(), 3);
    }

    #[test]
    fn only_an_inner_point_of_four_or_more_has_a_bin() {
        let line = |n: usize| (0..n).map(|i| SpunPoint::line(i as f64, 5.0)).collect::<Vec<_>>();
        let three = line(3);
        let src = Points { pts: &three, bin: 0.0, remove: None };
        assert!((0..3).all(|i| !src.removable(i)), "three points: no bin (the profile needs three)");
        let four = line(4);
        let src = Points { pts: &four, bin: 0.0, remove: None };
        let bins: Vec<bool> = (0..4).map(|i| src.removable(i)).collect();
        assert_eq!(bins, [false, true, true, false], "four points: the two on the axis have none");
    }
}
