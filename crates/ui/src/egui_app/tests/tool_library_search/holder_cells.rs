//! #7024: the detail card of a document tool tells a drawn holder profile, a
//! library holder and no holder apart, before and after a tool library export
//! and import (flow v2: the Holder and Gauge columns are rows of the card). An
//! unknown gauge length is explained in its hover and never read off the
//! outline; the line under the holder says what the collision checks use, and
//! for a tool without a holder it names the holder cylinder. The search finds
//! a drawn holder by its text and the card's drawing has its holder block.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests; no HSMWorks material involved.

use camcraft_app::commands::{AddTool, SetToolBody};
use egui_kittest::kittest::NodeT;
use camcraft_app::tool_body;
use camcraft_app::spun::SpunPoint;

use super::*;

const LINKED: &str = "A linked";
const DRAWN: &str = "B outline";
const BARE: &str = "C bare";
/// The library holder of [`LINKED`]; its gauge column is this entry's.
const HOLDER: &str = "BT40 ER32";

/// The Document list with one 6 mm end mill in each of the three states.
/// The drawn profile is the issue's own.
fn three_tools() -> H {
    let mut h = open_on(ToolSource::Document);
    let Some((_, mill)) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL") else {
        panic!("the catalog has a 6 mm end mill");
    };
    let st = &mut h.state_mut().state;
    for name in [LINKED, DRAWN, BARE] {
        let cmd = AddTool::new(&st.world, name, mill.clone()).unwrap_or_else(|e| panic!("add {name}: {e}"));
        st.history.execute(&st.world, cmd);
    }
    let points = [(40.0, 0.0), (40.0, 15.0), (75.0, 22.0), (75.0, 0.0)].map(|(z, r)| SpunPoint::line(z, r)).to_vec();
    let drawn = SetToolBody::spun(&st.world, DRAWN, Some(points)).unwrap_or_else(|e| panic!("drawn: {e}"));
    st.history.execute(&st.world, drawn);
    let linked = SetToolBody::library(&st.world, LINKED, HOLDER, None, None).unwrap_or_else(|e| panic!("linked: {e}"));
    st.history.execute(&st.world, linked);
    st.doc_version += 1;
    h.run_steps(3);
    h
}

/// Select `name` and give the texts of its card.
fn card(h: &mut H, name: &str) -> Vec<String> {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.document.selected = Some(name.to_owned());
    }
    h.run_steps(4);
    let list = library_window(h).query_all_by_role_and_label(Role::Button, name).next().map_or(0.0, |n| n.rect().right());
    library_window(h)
        .query_all_by_role(Role::Label)
        .filter(|n| n.rect().left() > list)
        .filter_map(|n| n.accesskit_node().label().or_else(|| n.accesskit_node().value()))
        .collect()
}

/// The library reference's gauge length plus its stick-out, as shown.
fn gauge_of(h: &H, name: &str) -> String {
    let st = &h.state().state;
    let r = model::find_by_name(&st.world, name).and_then(|e| tool_body::body_of(&st.world, &e)).and_then(|b| b.library);
    let r = r.unwrap_or_else(|| panic!("{name} is in a library holder"));
    crate::egui_app::tool_library_dialog::list::compact(r.gauge_len + r.projection, st.units())
}

fn the_three_cards_differ(h: &mut H, when: &str) {
    let g = gauge_of(h, LINKED);
    let [linked, drawn, bare] = [LINKED, DRAWN, BARE].map(|n| card(h, n));
    let has = |card: &[String], text: &str| card.iter().any(|t| t == text);
    assert!(has(&linked, &format!("{HOLDER} x {g}")) && has(&linked, &format!("{g} mm")), "{when}: the library holder and its gauge {g}: {linked:?}");
    assert!(has(&drawn, "Drawn") && has(&drawn, "Unknown"), "{when}: the drawn profile, its gauge unknown: {drawn:?}");
    assert!(has(&bare, "No holder") && !has(&bare, "Unknown"), "{when}: no holder: {bare:?}");
}

#[test]
fn a_drawn_a_linked_and_no_holder_read_apart_before_and_after_export_and_import() {
    let mut h = three_tools();
    the_three_cards_differ(&mut h, "before the export");

    let dir = std::env::temp_dir().join(format!("camcraft-7024-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("test folder: {e}"));
    let path = dir.join("shop.camtools");
    h.state_mut().state.export_tool_library_to(&path);
    let mut back = open_on(ToolSource::Document);
    assert!(!has(&back, DRAWN), "a new document");
    back.state_mut().state.import_tool_library_from(&path);
    back.run_steps(3);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(has(&back, DRAWN), "the import landed: {}", back.state().state.status);
    the_three_cards_differ(&mut back, "after the import");
}

#[test]
fn the_card_says_what_the_checks_use_and_why_a_gauge_is_unknown() {
    let mut h = three_tools();
    let says = |card: &[String], words: &str| card.iter().any(|t| t.contains(words));
    let drawn = card(&mut h, DRAWN);
    assert!(says(&drawn, "the collision checks use its shape"), "the drawn profile is checked: {drawn:?}");
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    library_window(&h).get_by_label("Unknown").hover();
    h.run_steps(30);
    assert!(h.query_all_by_label_contains("states no gauge length").next().is_some(), "the unknown gauge says why");
    let tool = super::super::tool_library_editor::tool(&h, BARE);
    let (judged, body) = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, BARE).unwrap_or_else(|| panic!("{BARE}"));
        tool_body::judged(&st.world, &e, tool).unwrap_or_else(|e| panic!("{e}"))
    };
    assert!(body.is_none() && judged.holder_d > 0.0 && judged.holder_len > 0.0, "the checks read a cylinder");
    let cylinder = format!("holder cylinder from the tool's dimensions, Ø{} x {} mm", judged.holder_d, judged.holder_len);
    let bare = card(&mut h, BARE);
    assert!(says(&bare, &cylinder), "no holder names {cylinder}: {bare:?}");
}

/// A shipped tool states no holder: its card has no such section.
#[test]
fn a_shipped_tool_says_nothing_of_a_holder() {
    let mut h = open_on(ToolSource::Catalog);
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.library.selected = Some("EM-0800-4FL".to_owned());
    }
    h.run_steps(4);
    assert!(has(&h, "Geometry") || library_window(&h).query_all_by_label_contains("Flute length").next().is_some());
    assert!(!has(&h, "No holder") && library_window(&h).query_all_by_label_contains("collision checks").next().is_none());
}

/// The drawing of the card has the bands of the holder that the checks read.
#[test]
fn the_card_drawing_of_a_drawn_holder_has_its_block() {
    let mut h = three_tools();
    let bands = |h: &mut H, name: &str| {
        card(h, name);
        crate::egui_app::tool_library_dialog::model::last_card().expect("card drawing").bands.clone()
    };
    let (linked, drawn) = (bands(&mut h, LINKED), bands(&mut h, DRAWN));
    assert!(!linked.is_empty() && !drawn.is_empty() && linked != drawn, "each its own block: {linked:?} {drawn:?}");
}

#[test]
fn the_search_finds_a_drawn_holder_by_its_text() {
    let mut h = three_tools();
    search(&mut h, "drawn");
    assert!(has(&h, DRAWN) && !has(&h, LINKED) && !has(&h, BARE), "the drawn one only");
    search(&mut h, HOLDER);
    assert!(has(&h, LINKED) && !has(&h, DRAWN) && !has(&h, BARE), "the linked one only");
    search(&mut h, "holder");
    assert!(!has(&h, BARE), "a tool without a holder is not found by \"holder\"");
}
