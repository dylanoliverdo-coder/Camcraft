//! #6137: the entries that write rpm or feed without an rpm or flute
//! edit. "Add material" copies the default row whole (the choice and the
//! default row stand); a new tool type seeds its own rpm and the page
//! says so with a state word only (the hold does not apply).
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own tests over the draft and the AccessKit tree; no
//! HSMWorks material involved.

use super::super::tool_library_editor::{click_window_button, draft, library_window};
use super::super::tool_library_recipes::pick_from_menu;
use super::super::*;
use super::{brass, open};
use crate::egui_app::tool_library_dialog::recipes_actions::ADD;
use crate::egui_app::tool_library_dialog::recipes_held::{self as held, Notice};
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::WorkMaterial;
use crate::state::ToolUi;
use egui::accesskit::Role;

#[test]
fn add_material_copies_the_default_row_and_keeps_the_hold() {
    let mut h = shell_harness();
    open(&mut h);
    click_window_button(&mut h, "Hold chip load");
    let (rpm, feed) = (draft(&mut h).rpm, draft(&mut h).feed);
    pick_from_menu(&mut h, ADD, WorkMaterial::Copper.label());
    let row = draft(&mut h).cutting.iter().find(|r| r.material == Some(WorkMaterial::Copper)).copied();
    assert_eq!(row, Some(CuttingRow::plain(Some(WorkMaterial::Copper), rpm, feed)), "the new row is the default row, whole");
    assert_eq!((draft(&mut h).rpm, draft(&mut h).feed), (rpm, feed), "the default row stands");
    assert!(library_window(&h).query_all_by_label_contains("keeps the chip load").next().is_some(), "Hold chip load is still the choice");
    assert_eq!(brass(&mut h).feed, 1200.0, "the Brass row is not touched");
}

fn said(rpm0: f64, t: &ToolUi) -> Option<String> {
    let ctx = egui::Context::default();
    let mut out = None;
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
        held::kind_switched(ui, t, rpm0);
        out = ui.data(|d| d.get_temp::<Notice>(held::notice_id())).map(|n| n.text.to_string());
    });
    full.textures_delta.clear();
    out
}

#[test]
fn a_tool_type_switch_that_seeds_the_rpm_shows_a_state_word_and_no_reason() {
    let t = ToolUi { rpm: 10_000.0, feed: 900.0, flutes: Some(3), ..ToolUi::default() };
    let line = said(0.0, &t).unwrap_or_default();
    assert_eq!(line, "Rpm set by tool type: 10000", "a state word, no reason sentence");
    assert!(!line.contains("hold") && !line.contains("feed") && !line.contains(';'), "{line}");
    assert_eq!(said(10_000.0, &t), None, "a switch that leaves the rpm says nothing");
}

#[test]
fn the_type_combo_switch_to_a_spinning_tool_seeds_the_rpm_and_the_line_shows_on_the_tab() {
    let mut h = shell_harness();
    open(&mut h);
    click_window_button(&mut h, "Hold chip load");
    click_window_button(&mut h, "Tool");
    {
        let d = draft(&mut h);
        d.kind = 12; // plasma torch: no spindle
        d.rpm = 0.0;
    }
    h.run_steps(2);
    library_window(&h).get_by_role_and_label(Role::ComboBox, "Type").click();
    h.run_steps(2);
    let Some(node) = h.query_all_by_role_and_label(Role::Button, "End mill").next() else { panic!("the Type combo has End mill") };
    node.click();
    h.run_steps(3);
    assert_eq!(draft(&mut h).rpm, 10_000.0, "the new type seeds its rpm");
    click_window_button(&mut h, crate::egui_app::tool_library_dialog::recipes_tab::TAB);
    assert!(
        library_window(&h).query_all_by_label_contains("Rpm set by tool type").next().is_some(),
        "the Recipes line shows the state word"
    );
    assert!(library_window(&h).query_all_by_label_contains("hold does not apply").next().is_none(), "no reason on the page");
}

/// A notice of one tool does not show on another tool whose draft has the
/// same rpm, feed and flute count (the common case of two default tools).
#[test]
fn a_notice_of_one_tool_is_not_shown_on_another_tool_with_the_same_numbers() {
    let a = ToolUi { name: "Tool A".to_owned(), rpm: 10_000.0, feed: 900.0, flutes: Some(3), ..ToolUi::default() };
    let b = ToolUi { name: "Tool B".to_owned(), ..a.clone() };
    let ctx = egui::Context::default();
    let (mut own, mut other) = (None, None);
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
        held::kind_switched(ui, &a, 0.0);
        held::strip(ui, &a);
        own = ui.data(|d| d.get_temp::<Notice>(held::notice_id())).map(|n| n.text.to_string());
        held::strip(ui, &b);
        other = ui.data(|d| d.get_temp::<Notice>(held::notice_id())).map(|n| n.text.to_string());
    });
    full.textures_delta.clear();
    assert_eq!(own.as_deref(), Some("Rpm set by tool type: 10000"), "the tool that was edited keeps its notice");
    assert_eq!(other, None, "another tool with the same numbers does not show it");
}

/// Two tools with the same name and the same numbers (two new tools) but another tool number.
#[test]
fn a_notice_is_bound_to_the_tool_number_as_well_as_the_name() {
    let a = ToolUi { name: "Tool".to_owned(), number: 1, rpm: 10_000.0, feed: 900.0, flutes: Some(3), ..ToolUi::default() };
    let b = ToolUi { number: 2, ..a.clone() };
    let ctx = egui::Context::default();
    let mut other = None;
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
        held::kind_switched(ui, &a, 0.0);
        held::strip(ui, &b);
        other = ui.data(|d| d.get_temp::<Notice>(held::notice_id())).map(|n| n.text.to_string());
    });
    full.textures_delta.clear();
    assert_eq!(other, None, "the same name and numbers with another tool number does not show it");
}
