//! Tests: a pick in the menu of a fixture's item line, and of "Add workholding".
//! Provenance: our own test helper.

use egui_kittest::kittest::Queryable;

use super::test_harness::Harness;

/// Open the menu of fixture `name` and click `item`.
pub(super) fn item_menu<S>(h: &mut Harness<'_, S>, name: &str, item: &str) {
    pick(h, &super::fixture_rows::menu_name(name), item);
}

/// Open "Add workholding" and click `item`.
pub(super) fn add<S>(h: &mut Harness<'_, S>, item: &str) {
    pick(h, super::fixtures_page::ADD, item);
}

fn pick<S>(h: &mut Harness<'_, S>, button: &str, item: &str) {
    h.get_by_label(button).click();
    h.run_steps(3);
    h.get_by_label(item).click();
    h.run_steps(3);
}
