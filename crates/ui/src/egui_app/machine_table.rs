//! The machine editor's overview (#745, #5960): the `Machine::rows` facts
//! as label | value rows in the SolidCraft kit's table (`table_custom`),
//! compact and headless. A value too long for its cell is cut by the kit,
//! which shows the whole value on hover; rows do not grow. The rows are
//! read-only and have no command. The setup's Machine page keeps the
//! `egui::Grid` of `machine_grid.rs`: its rows would take the kit's
//! compact row height (28 points) and push its buttons below a 720 px
//! window.
//!
//! Provenance: our own layout over the SolidCraft kit's table; no HSMWorks
//! material involved.

use camcraft_app::machine::Machine;
use camcraft_app::units::Unit;
use egui::Ui;
use solidcraft_ui_kit::{Column, Text, table_custom};

use super::kit_table::{Face, cell_width, revealed};

/// The column names, for automation (the table shows no head).
const LABEL: &str = "Property";
const VALUE: &str = "Value";

/// Draw `m` as label | value rows.
pub(super) fn machine_table(ui: &mut Ui, id: &str, m: &Machine, unit: Unit) {
    let rows = m.rows(unit);
    let label_w = cell_width(ui, rows.iter().map(|(k, _)| *k), Face::Cell);
    let columns = [Column::new(LABEL, 0.0).min_content_width(label_w), Column::new(VALUE, 1.0).flex().min_content_width(60.0)];
    table_custom(ui, id, &columns, "", |ui, table| {
        table.compact();
        for (label, value) in &rows {
            let mut reveal = false;
            // The row is named by label and value, so the label's own
            // cell is the one node that carries the label alone.
            let key = format!("{label} {value}");
            let row = table.row(ui, &key, false, |row| {
                row.cell(|ui| revealed(ui, &mut reveal, |ui| solidcraft_ui_kit::text(ui, label, Text::Cell)));
                row.cell(|ui| solidcraft_ui_kit::text(ui, value, Text::Cell));
            });
            if reveal || row.gained_focus() {
                table.reveal_row(row.rect);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::test_harness::Harness;
    use egui_kittest::kittest::Queryable;

    fn machine() -> Machine {
        crate::egui_app::sinker_machine_tests::sinker()
    }

    /// Each row is named "label value" and the label cell is the one node
    /// named with the label alone, so a screen reader hears each label once.
    #[test]
    fn each_row_is_named_label_and_value_and_its_label_is_one_node() {
        let m = machine();
        let mut h = Harness::builder().with_size(egui::vec2(480.0, 400.0)).build_ui(|ui| machine_table(ui, "t", &machine(), Unit::Millimeters));
        h.run();
        let rows = m.rows(Unit::Millimeters);
        assert!(rows.len() >= 7, "the overview states its facts: {rows:?}");
        for (label, value) in &rows {
            assert_eq!(h.query_all_by_label(label).count(), 1, "{label:?} is named by one node");
            assert!(h.query_by_label(&format!("{label} {value}")).is_some(), "the row {label:?} is named with its value");
        }
    }

    /// A row that takes the keyboard in a short scrolled pane is revealed.
    #[test]
    fn a_focused_row_below_the_fold_is_scrolled_into_view() {
        let m = machine();
        let (label, value) = m.rows(Unit::Millimeters).pop().expect("a last row");
        let mut h = Harness::builder().with_size(egui::vec2(480.0, 90.0)).build_ui(|ui| {
            egui::ScrollArea::vertical().show(ui, |ui| machine_table(ui, "t", &machine(), Unit::Millimeters));
        });
        h.run();
        let name = format!("{label} {value}");
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 90.0));
        assert!(!view.contains(h.get_by_label(&name).rect().center()), "the last row starts below the fold");
        h.get_by_label(&name).focus();
        h.run_steps(10);
        assert!(view.contains(h.get_by_label(&name).rect().center()), "the focused row scrolled into view: {:?}", h.get_by_label(&name).rect());
    }
}
