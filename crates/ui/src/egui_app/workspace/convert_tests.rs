//! #5229: the one-way converter of saved panel setups, on real setups
//! that the egui_dock builds of CamCraft saved (tests/fixtures/
//! egui_dock_setups, written by the stack base's own `Workspace::save`).
//! Gate map: covers ui::egui_app::workspace (convert, setups).
//! Provenance: our own tests; no HSMWorks material involved.

use solidcraft_panel_layout::{Layout, SectionLocation, Zone};

use super::test_hooks::old_setup;
use super::{convert, engine, places, setups, Workspace};
use crate::egui_app::shell::Tab;

fn converted(name: &str) -> Layout {
    convert::convert(&old_setup(name)).unwrap_or_else(|e| panic!("{name} converts: {e}"))
}

fn zone(l: &Layout, tab: &Tab) -> Zone {
    places::section_of(l, tab).unwrap_or_else(|| panic!("{tab:?} is open")).location.zone()
}

fn width(l: &Layout, tab: &Tab) -> f32 {
    let s = places::section_of(l, tab).unwrap_or_else(|| panic!("{tab:?} is open"));
    places::column_width(l, s).unwrap_or(f32::NAN)
}

#[test]
fn every_old_setup_fixture_converts_and_the_engine_takes_it() {
    for name in [
        "default",
        "machines_beside_properties",
        "properties_folded",
        "browser_folded",
        "debug_below_properties",
        "machines_floating",
        "browser_closed",
        "old_build_with_tools_tab",
        "old_build_collapsed_flag",
    ] {
        let layout = converted(name);
        assert!(engine::Engine::new(layout).is_ok(), "{name}: the engine validates the converted layout");
    }
}

#[test]
fn an_old_default_setup_converts_to_the_default_cards() {
    let l = converted("default");
    assert_eq!(zone(&l, &Tab::Browser), Zone::Left, "Browser at the left");
    assert_eq!(zone(&l, &Tab::Properties), Zone::Right, "Properties at the right");
    assert!((width(&l, &Tab::Browser) - 229.0).abs() < 1.0, "the old width: {}", width(&l, &Tab::Browser));
    assert!((width(&l, &Tab::Properties) - 296.0).abs() < 1.0, "the old width: {}", width(&l, &Tab::Properties));
    assert!(engine::instance_of(&Tab::Viewport).is_none(), "the view is no card");
    assert_eq!(l.sections.len(), 2, "two cards, the view between: {:?}", l.sections);
}

#[test]
fn an_old_tab_group_keeps_its_tabs_and_its_active_tab() {
    let l = converted("machines_beside_properties");
    let s = places::section_of(&l, &Tab::Properties).expect("Properties");
    let tabs: Vec<Tab> = s.tabs.iter().filter_map(|i| engine::tab_of(&i.0)).collect();
    assert_eq!(tabs, [Tab::Properties, Tab::Machines, Tab::AiChat], "one card, the old tab order");
    assert_eq!(engine::tab_of(&s.active.0), Some(Tab::Machines), "the old active tab");
}

#[test]
fn an_old_stacked_pane_shares_its_column() {
    let l = converted("debug_below_properties");
    let (p, d) = (places::section_of(&l, &Tab::Properties).expect("Properties"), places::section_of(&l, &Tab::DebugInfo).expect("Debug info"));
    assert_eq!(p.column, d.column, "stacked top over bottom: one column");
    let order: Vec<_> = l.sections.iter().filter(|s| s.column == p.column).map(|s| s.id.clone()).collect();
    assert_eq!(order, [p.id.clone(), d.id.clone()], "Debug info under Properties");
    let (pe, de) = (p.preferred_extent.unwrap_or(0.0), d.preferred_extent.unwrap_or(0.0));
    assert!(de < pe && de > 0.0, "the old heights (0.6 over 0.4): {pe} vs {de}");
}

#[test]
fn an_old_float_converts_to_a_floating_card_at_its_place() {
    let l = converted("machines_floating");
    let s = places::section_of(&l, &Tab::Machines).expect("Machines");
    let SectionLocation::Floating { origin } = &s.location else { panic!("a floating card: {:?}", s.location) };
    assert!((origin.x - 407.0).abs() < 1.0 && (origin.y - 207.0).abs() < 1.0, "at its old place: {origin:?}");
    assert!((s.size.width - 306.0).abs() < 1.0, "at its old width: {:?}", s.size);
}

#[test]
fn an_old_folded_pane_keeps_its_fold_and_its_open_width() {
    for (name, tab, open) in [("properties_folded", Tab::Properties, 296.0), ("browser_folded", Tab::Browser, 229.0)] {
        let l = converted(name);
        let s = places::section_of(&l, &tab).expect("docked");
        assert!(s.collapsed, "{name}: the fold mark keeps the fold");
        let w = width(&l, &tab);
        assert!((w - open).abs() < 2.0, "{name}: the open width, not the strip's: {w}");
    }
}

#[test]
fn an_old_setup_without_the_fold_mark_loads_open() {
    let l = converted("old_build_collapsed_flag");
    assert!(l.sections.iter().all(|s| !s.collapsed), "before folds, a collapsed flag did nothing");
}

#[test]
fn an_old_closed_pane_stays_closed() {
    let l = converted("browser_closed");
    assert!(!places::is_open(&l, &Tab::Browser), "Browser stays closed");
    assert!((width(&l, &Tab::Properties) - 359.0).abs() < 1.0, "Properties at its old width");
}

#[test]
fn an_old_setup_that_breaks_the_permanence_law_is_refused_by_name() {
    let why = convert::convert(&old_setup("viewport_floating_bad")).expect_err("refused");
    assert!(why.contains("floating window"), "{why}");
    let mut two = old_setup("default");
    two["surfaces"][0]["Main"]["nodes"][1]["Leaf"]["tabs"] = serde_json::json!(["Viewport"]);
    let why = convert::convert(&two).expect_err("refused");
    assert!(why.contains("2 viewports"), "{why}");
    let mut twice = old_setup("default");
    twice["surfaces"][0]["Main"]["nodes"][1]["Leaf"]["tabs"] = serde_json::json!(["Properties"]);
    let why = convert::convert(&twice).expect_err("refused");
    assert!(why.contains("saved twice"), "{why}");
}

#[test]
fn a_hand_edited_setup_is_refused_never_a_crash() {
    let mut unknown = old_setup("default");
    unknown["surfaces"][0]["Main"]["nodes"][1]["Leaf"]["tabs"] = serde_json::json!(["Spindle"]);
    assert!(convert::convert(&unknown).is_err_and(|e| e.contains("unknown pane")), "an unknown pane");
    let mut huge = old_setup("default");
    huge["surfaces"][0]["Main"]["nodes"] = serde_json::Value::Array(vec![serde_json::json!("Empty"); 5000]);
    assert!(convert::convert(&huge).is_err(), "a tree without end");
    assert!(convert::convert(&serde_json::json!({ "surfaces": [] })).is_err(), "no main area");
    assert!(setups::decode_setup(&serde_json::json!({ "camcraft_layout": 99 })).is_err(), "a future form");
    assert!(setups::decode_setup(&serde_json::json!(7)).is_err(), "not an object");
}

#[test]
fn a_converted_setup_saves_in_the_new_form_and_reads_back() {
    let old = old_setup("machines_beside_properties");
    let ws = Workspace::load(&old).expect("loads through the converter");
    let new = ws.save().expect("writable");
    assert!(new.get(setups::LAYOUT_MARK).is_some(), "saved in this build's form");
    assert!(new.get("surfaces").is_none(), "not the old form");
    let back = Workspace::load(&new).expect("reads back");
    assert_eq!(back.arrangement(), ws.arrangement(), "the same arrangement");
    // The load never writes the old value: it stays readable by the old build.
    assert_eq!(old, old_setup("machines_beside_properties"));
}
