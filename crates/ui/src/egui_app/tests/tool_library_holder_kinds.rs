//! Page 9 (flow v2 slice 34b): the Holders page shows each holder of the
//! library and each connection kind of a document holder, and the search
//! finds each of them by its name, its taper, its clamp and its shank size.
//! The expected rows come from `holder_library::library()` and from
//! `ConnectionCode`, not from the page's own row builder.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests; no HSMWorks material involved.

use camcraft_app::commands::UpsertDocumentComponent;
use camcraft_app::component::{ComponentKind, ToolComponent};
use camcraft_app::component_geometry::{ComponentBody, ComponentGeometry};
use camcraft_app::connection_code::ConnectionCode;
use camcraft_app::holder_library::{self, Clamp};
use camcraft_app::spun::SpunPoint;

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::tool_library_components::shop;
use super::super::tool_library_editor::{H, click_window_button, library_window};
use super::super::*;
use super::open_holders;
use crate::egui_app::tool_library_dialog::{holder_shelf, holders, item_actions};

fn set_query(h: &mut H, text: &str) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.holders.filter = text.to_owned();
    }
    h.run_steps(3);
}

/// The names of the rows that the page lists now, in the library's groups.
fn listed(h: &H) -> Vec<String> {
    let view = h.state().state.tool_list.holders.view();
    view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.name.clone())).collect()
}

fn code(text: &str) -> ConnectionCode {
    ConnectionCode::parse(text).unwrap_or_else(|e| panic!("connection code {text}: {e}"))
}

#[test]
fn each_library_holder_is_listed_and_found_by_name_taper_clamp_and_bore() {
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    let lib = holder_library::library();
    assert!(lib.len() >= 40, "the library of main: {} holders", lib.len());
    let mut all = listed(&h);
    all.sort();
    let mut want: Vec<String> = lib.iter().map(|e| e.name()).collect();
    want.sort();
    assert_eq!(all, want, "with no search the page lists each holder of the library once");
    for e in &lib {
        let name = e.name();
        // A clamp kind and a bore of the entry, from the entry itself.
        let bore = match e.clamp {
            Clamp::Er(er) => er.max_bore,
            Clamp::Weldon { bore, .. } | Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => bore,
            // A clamp kind that a later change adds states its own range.
            #[allow(unreachable_patterns)]
            _ => crate::egui_app::tool_library_dialog::holder_view::clamps(e).1,
        };
        let taper = e.taper.map_or("straight shank", |t| t.name);
        let words = match e.clamp {
            Clamp::Er(_) => "collet",
            Clamp::Weldon { .. } => "weldon",
            Clamp::Shrink { .. } => "shrink",
            Clamp::Hydraulic { .. } => "hydraulic",
            #[allow(unreachable_patterns)]
            _ => "chuck",
        };
        for query in [name.clone(), format!("{taper} {words}"), format!("{} {}", name.to_lowercase(), bore)] {
            set_query(&mut h, &query);
            assert!(listed(&h).contains(&name), "the search {query:?} finds {name}");
        }
    }
    // A search that nothing matches lists nothing, and no holder matches a clamp it lacks.
    set_query(&mut h, "no such holder zz");
    assert!(listed(&h).is_empty());
    set_query(&mut h, "hydraulic");
    let hyd = listed(&h);
    assert!(!hyd.is_empty() && hyd.iter().all(|n| lib.iter().any(|e| e.name() == *n && matches!(e.clamp, Clamp::Hydraulic { .. }))), "{hyd:?}");
}

/// One adapter or holder of the document for a connection on each side.
fn document_row(id: &str, mcs: &str, csw: &str) -> (ToolComponent, ComponentGeometry) {
    let p = SpunPoint::line;
    let body = ComponentBody::new(vec![p(0.0, 0.0), p(0.0, 25.0), p(50.0, 25.0), p(50.0, 0.0)], -50.0).expect("body");
    let kind = ComponentKind::AdaptiveItem { mcs: code(mcs), csw: code(csw) };
    let c = ToolComponent::new(id, &format!("Doc {id}"), kind).unwrap_or_else(|e| panic!("{id}: {e:?}"));
    (c, ComponentGeometry::axial("CSW", 50.0, Some(body)).expect("geometry"))
}

/// Each connection kind of `ConnectionCode`, as a text of the code.
const KINDS: [&str; 14] = [
    "BT40", "CAT40", "HSK-A63", "PSC 63", "KM 63", "ER32", "WELDON 20", "CYL 20", "TTS", "VDI 30", "BMT 55", "RECT 20x20", "ARBOR 22",
    "CUSTOM:Zeta",
];

#[test]
fn a_document_holder_of_each_connection_kind_is_listed_and_found() {
    let mut h = shell_harness();
    h.run_steps(2);
    let mut want: Vec<(String, String)> = Vec::new();
    for (n, kind) in KINDS.iter().enumerate() {
        // As the tool side of a BT40 holder, and as the machine side of an adapter on a plain shank.
        for (id, mcs, csw) in [(format!("tool-{n:02}x"), "BT40", *kind), (format!("mach-{n:02}x"), *kind, "CYL 20")] {
            let (c, g) = document_row(&id, mcs, csw);
            let st = &mut h.state_mut().state;
            let cmd = UpsertDocumentComponent::new(&st.world, c, g).expect("upsert");
            st.history.execute(&st.world, cmd);
            want.push((format!("Doc {id}"), if id.starts_with("tool-") { csw.to_owned() } else { mcs.to_owned() }));
        }
    }
    h.state_mut().state.doc_version += 1;
    h.run_steps(2);
    open_holders(&mut h);
    let shown = listed(&h);
    for (name, side) in &want {
        assert!(shown.contains(name), "{name} ({side}) is listed");
    }
    for (name, side) in &want {
        // The text of the code as the page writes it, in lower case.
        let text = code(side).to_string();
        set_query(&mut h, &text);
        assert!(listed(&h).contains(name), "the search {text:?} finds {name}");
        set_query(&mut h, name);
        assert_eq!(listed(&h), vec![name.clone()], "the name finds the one row");
    }
    // The library rows of the same page are still there beside them.
    set_query(&mut h, "");
    assert_eq!(listed(&h).len(), want.len() + holders::rows().len());
}

fn off(h: &H, label: &str) -> bool {
    library_window(h).get_by_role_and_label(Role::Button, label).accesskit_node().is_disabled()
}

fn open_more(h: &mut H) {
    library_window(h).get_by_role_and_label(Role::ComboBox, item_actions::MORE).click();
    h.run_steps(3);
}

fn remove_is_off(h: &mut H) -> bool {
    open_more(h);
    h.get_by_role_and_label(Role::Button, holder_shelf::REMOVE).accesskit_node().is_disabled()
}

fn pick(h: &mut H, name: &str) {
    set_query(h, name);
    click_window_button(h, name);
}

const MINE: &str = "BT40 CYL 20";

/// A holder of the document that a tool stands on cannot be removed; one that
/// no tool uses can, and a shipped holder never.
#[test]
fn remove_is_open_only_for_an_unused_holder_of_the_document() {
    let mut used = shell_harness();
    used.run_steps(2);
    shop(&mut used, true);
    open_holders(&mut used);
    pick(&mut used, MINE);
    assert!(remove_is_off(&mut used), "two tools stand on {MINE}");
    let mut free = shell_harness();
    free.run_steps(2);
    shop(&mut free, false);
    open_holders(&mut free);
    pick(&mut free, MINE);
    assert!(!remove_is_off(&mut free), "no tool stands on {MINE}");
    let mut shipped = shell_harness();
    shipped.run_steps(2);
    open_holders(&mut shipped);
    pick(&mut shipped, "BT40 ER32");
    assert!(remove_is_off(&mut shipped), "a shipped holder is read-only");
}

/// Duplicate starts from a component: a holder with a spindle taper is one, a
/// straight-shank chuck is not.
#[test]
fn only_a_holder_with_a_taper_can_be_duplicated() {
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    let straight = holder_library::library().into_iter().find(|e| e.taper.is_none()).map(|e| e.name()).expect("a straight-shank chuck");
    pick(&mut h, &straight);
    assert!(off(&h, item_actions::DUPLICATE), "{straight} has no taper: no copy");
    pick(&mut h, "BT40 ER32");
    assert!(!off(&h, item_actions::DUPLICATE), "BT40 ER32 has a copy");
}

/// A selection that the search hides is no target of an action.
#[test]
fn a_selection_that_the_search_hides_is_dropped() {
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    pick(&mut h, "BT40 ER32");
    assert!(!off(&h, item_actions::DUPLICATE));
    set_query(&mut h, "zzzz no such holder");
    let held = h.state().state.tool_library.as_ref().map(|v| (v.holders.open.clone(), v.holders.mine.clone()));
    assert_eq!(held, Some((None, None)), "nothing is selected now");
    assert!(off(&h, item_actions::DUPLICATE), "so no action has a target");
}

/// The sources: "Shipped" has no holder of the document, "In project" has it.
#[test]
fn the_sources_keep_the_documents_holders_apart_from_the_shipped_ones() {
    let mut h = shell_harness();
    h.run_steps(2);
    shop(&mut h, false);
    open_holders(&mut h);
    let name = "BT40 CYL 20";
    let at = |h: &mut H, source: &str| {
        if let Some(v) = h.state_mut().state.tool_library.as_mut() {
            v.holders.browse.source = holder_shelf::SOURCES.iter().position(|s| *s == source).expect("the source");
        }
        h.run_steps(3);
        listed(h)
    };
    assert!(at(&mut h, "All").iter().any(|n| n == name));
    assert!(at(&mut h, "In project").iter().any(|n| n == name), "In project lists the document's own holder");
    let shipped = at(&mut h, "Shipped");
    assert!(!shipped.iter().any(|n| n == name), "Shipped lists none of the document");
    assert_eq!(shipped.len(), holders::rows().len());
}
