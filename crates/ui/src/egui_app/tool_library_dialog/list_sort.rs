//! #5960: the column sort of the tool library list, on the SolidCraft kit's
//! `sort_header` and `Sort` (a click steps A to Z, Z to A, then back to
//! the listed order). The order is view state kept in egui memory: it
//! queues no command and changes no tool.
//! Provenance: our own ordering over the list rows; the header control is
//! the SolidCraft kit's. No HSMWorks material involved.

use std::cmp::Ordering;

use egui::Ui;
use solidcraft_ui_kit::{Sort, natural_cmp, sort_header};

use crate::egui_app::browser_tree::kind_name;
use crate::state::ToolRow;

/// The columns whose head sorts the rows: T to Recipes (not the drawing
/// and not the mark).
const SORTED: std::ops::RangeInclusive<usize> = 1..=9;

/// The sorted column and its direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Order {
    pub(crate) column: usize,
    pub(crate) sort: Sort,
}

fn key() -> egui::Id {
    egui::Id::unique("tool_library_sort")
}

/// The order the list is drawn in now.
pub(crate) fn current(ctx: &egui::Context) -> Order {
    ctx.data(|d| d.get_temp(key())).unwrap_or_default()
}

/// Draw the head of `column` as a sort control; false leaves the plain
/// kit heading (the drawing and the mark).
pub(super) fn header(ui: &mut Ui, column: usize, label: &str) -> bool {
    if !SORTED.contains(&column) {
        return false;
    }
    let order = current(ui.ctx());
    let mut sort = if order.column == column { order.sort } else { Sort::Listed };
    let before = sort;
    sort_header(ui, label, &mut sort);
    if sort != before {
        ui.ctx().data_mut(|d| d.insert_temp(key(), Order { column, sort }));
    }
    true
}

/// What a row is sorted by in one column; `None` is a row without it.
enum Key<'a> {
    Text(Option<&'a str>),
    Number(Option<f64>),
}

fn key_of(r: &ToolRow, column: usize) -> Key<'_> {
    let t = &r.tool;
    match column {
        1 => Key::Number(r.number.map(f64::from)),
        3 => Key::Text(Some(kind_name(t.kind))),
        4 => Key::Number(Some(t.diameter)),
        5 => Key::Number(Some(t.flute_len)),
        6 => Key::Number(t.flutes.map(f64::from)),
        7 => Key::Text(r.holder.as_deref()),
        8 => Key::Number(r.gauge),
        // A count of rows stays far inside f64's exact integers.
        9 => Key::Number(Some(t.cutting.len() as f64)),
        _ => Key::Text(Some(&r.name)),
    }
}

/// Two values in the sort's direction; a row without the value goes last
/// in both directions.
fn present<T>(a: Option<T>, b: Option<T>, cmp: impl Fn(T, T) -> Ordering, descending: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) if descending => cmp(b, a),
        (Some(a), Some(b)) => cmp(a, b),
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
    }
}

fn compare(a: &ToolRow, b: &ToolRow, column: usize, descending: bool) -> Ordering {
    match (key_of(a, column), key_of(b, column)) {
        (Key::Number(x), Key::Number(y)) => present(x, y, |x: f64, y: f64| x.total_cmp(&y), descending),
        (Key::Text(x), Key::Text(y)) => present(x, y, natural_cmp, descending),
        _ => Ordering::Equal,
    }
    // Equal keys keep a fixed order: by name.
    .then_with(|| natural_cmp(&a.name, &b.name))
}

/// Put `rows` in `order`; `Sort::Listed` leaves them as listed.
pub(super) fn apply(rows: &mut [&ToolRow], order: Order) {
    match order.sort {
        Sort::Listed => {}
        Sort::Ascending => rows.sort_by(|a, b| compare(a, b, order.column, false)),
        Sort::Descending => rows.sort_by(|a, b| compare(a, b, order.column, true)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of a catalog tool with this name, number and diameter.
    fn row(name: &str, number: Option<u32>, diameter: f64) -> ToolRow {
        let Some((_, mut tool)) = camcraft_app::tools::catalog().into_iter().next() else {
            panic!("the catalog has a tool");
        };
        tool.diameter = diameter;
        ToolRow { name: name.to_owned(), tool, number, holder: None, gauge: None, in_document: false, text: String::new() }
    }

    fn names(rows: &[&ToolRow]) -> Vec<String> {
        rows.iter().map(|r| r.name.clone()).collect()
    }

    #[test]
    fn a_number_column_sorts_by_value_and_a_missing_number_goes_last_both_ways() {
        let all = [row("b", Some(10), 6.0), row("a", None, 12.0), row("c", Some(2), 3.0)];
        let mut rows: Vec<&ToolRow> = all.iter().collect();
        apply(&mut rows, Order { column: 1, sort: Sort::Ascending });
        assert_eq!(names(&rows), ["c", "b", "a"], "T, A to Z: 2, 10, then no number");
        apply(&mut rows, Order { column: 1, sort: Sort::Descending });
        assert_eq!(names(&rows), ["b", "c", "a"], "T, Z to A: 10, 2, then no number");
        apply(&mut rows, Order { column: 4, sort: Sort::Ascending });
        assert_eq!(names(&rows), ["c", "b", "a"], "the diameter column reads the diameter: 3, 6, 12");
        apply(&mut rows, Order { column: 4, sort: Sort::Descending });
        assert_eq!(names(&rows), ["a", "b", "c"], "the diameter Z to A: 12, 6, 3");
        let listed = names(&rows);
        apply(&mut rows, Order { column: 4, sort: Sort::Listed });
        assert_eq!(names(&rows), listed, "the listed order leaves the rows");
    }

    #[test]
    fn a_text_column_puts_a_row_without_the_text_last_both_ways() {
        let mut all = [row("a", None, 1.0), row("b", None, 1.0), row("c", None, 1.0)];
        all[0].holder = Some("ER32".into());
        all[2].holder = Some("BT40".into());
        let mut rows: Vec<&ToolRow> = all.iter().collect();
        apply(&mut rows, Order { column: 7, sort: Sort::Ascending });
        assert_eq!(names(&rows), ["c", "a", "b"], "Holder, A to Z: BT40, ER32, then none");
        apply(&mut rows, Order { column: 7, sort: Sort::Descending });
        assert_eq!(names(&rows), ["a", "c", "b"], "Holder, Z to A: ER32, BT40, then none");
    }
}
