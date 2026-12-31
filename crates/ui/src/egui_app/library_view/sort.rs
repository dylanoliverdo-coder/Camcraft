//! #6570: the column sort of a library table, on the SolidCraft kit's
//! `sort_header` and `Sort` (a click steps A to Z, Z to A, then back to the
//! listed order). The tool library's `list_sort` in a form that any row type
//! can use: a cell is its text, and a row without the text goes last.
//! Provenance: our own ordering; the header control and the natural compare
//! are the SolidCraft kit's. No HSMWorks material involved.

use std::cmp::Ordering;

use egui::Ui;
use solidcraft_ui_kit::{Sort, natural_cmp, sort_header};

/// The sorted column and its direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Order {
    pub column: usize,
    pub sort: Sort,
}

/// Draw the head of `column` as a sort control.
pub(super) fn header(ui: &mut Ui, order: &mut Order, column: usize, label: &str) {
    let mut sort = if order.column == column { order.sort } else { Sort::Listed };
    let before = sort;
    sort_header(ui, label, &mut sort);
    if sort != before {
        *order = Order { column, sort };
    }
}

/// Put `rows` in `order` by the text of the sorted column; an empty text goes
/// last in both directions. Equal texts, and `Sort::Listed`, keep the order
/// that the caller listed them in.
pub(crate) fn apply<T>(rows: &mut [T], order: Order, text: impl Fn(&T, usize) -> &str) {
    let descending = match order.sort {
        Sort::Listed => return,
        Sort::Ascending => false,
        Sort::Descending => true,
    };
    rows.sort_by(|a, b| {
        let (a, b) = (text(a, order.column), text(b, order.column));
        match (a.is_empty(), b.is_empty()) {
            (false, false) if descending => natural_cmp(b, a),
            (false, false) => natural_cmp(a, b),
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: [[&str; 2]; 4] = [["b10", "Haas"], ["b9", ""], ["a", "Fanuc"], ["c", "Haas"]];

    fn sorted(column: usize, sort: Sort) -> Vec<&'static str> {
        let mut rows = ROWS;
        apply(&mut rows, Order { column, sort }, |r, c| r.get(c).copied().unwrap_or(""));
        rows.iter().map(|r| r[0]).collect()
    }

    #[test]
    fn a_column_sorts_in_natural_order_both_ways_and_listed_keeps_the_rows() {
        assert_eq!(sorted(0, Sort::Ascending), ["a", "b9", "b10", "c"]);
        assert_eq!(sorted(0, Sort::Descending), ["c", "b10", "b9", "a"]);
        assert_eq!(sorted(0, Sort::Listed), ["b10", "b9", "a", "c"]);
    }

    #[test]
    fn a_row_without_the_text_goes_last_both_ways_and_equal_texts_keep_their_order() {
        assert_eq!(sorted(1, Sort::Ascending), ["a", "b10", "c", "b9"]);
        assert_eq!(sorted(1, Sort::Descending), ["b10", "c", "a", "b9"]);
    }
}
