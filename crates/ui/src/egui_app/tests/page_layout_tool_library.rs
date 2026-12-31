//! #3892 (U1 of #3663): the named layout checks of the tool library
//! window. `page_layout.rs` is full, so the window's tests live here
//! (#1953: one named layout test for each page and window).
//! #6191: the same-row pixel tolerances left; the footer and the
//! buttons pass the one fit rule (`fit_rule::assert_reachable`) in the
//! window, scroll allowed.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::actions, ui::state.
//! Provenance: our own layout law over the egui_kittest AccessKit tree; no
//! HSMWorks material involved.

use super::page_layout_windows::assert_window_layout;
use crate::egui_app::tool_library_dialog::recipes_actions::{ADD, COPY, SUGGEST};
use crate::egui_app::tool_library_dialog::recipes_tab::TAB;
use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, frame, holder_view, holders, preview};
use super::*;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

fn library_window(h: &H) -> egui::Rect {
    h.query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tool library"))
        .map(|n| n.rect())
        .unwrap_or_else(|| panic!("the Tool library window is not open"))
}

/// A closed window (its ✕ clears `state.tool_library`) opens again from
/// the ribbon; the dock never gets a Tool library tab.
#[test]
fn the_tool_library_window_closes_and_opens_again() {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    let _ = library_window(&h);
    assert!(!h.state().dock.is_open(&Tab::Tools), "no dock tab");
    h.state_mut().state.tool_library = None;
    h.run_steps(2);
    assert!(
        !h.query_all_by_role(egui::accesskit::Role::Window)
            .any(|n| n.accesskit_node().label().as_deref() == Some("Tool library")),
        "a closed window is gone"
    );
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    let _ = library_window(&h);
}

/// #3893: a tool open in the window. The list folds into a rail on the
/// left; the editor stands right of it: (#4334) the header with the way
/// back and the name, the Tool and Details tabs, the rows, then the footer
/// with Duplicate, Cancel and Apply (at the right). #4336: the Tool tab's
/// rows and groups in the mock-up's order. #3897: the preview (its Side /
/// 3D toggle and the Dimensions and Holder toggles) stands right of the
/// rows, under the heading. #3896: the Recipes tab stands between Tool and Details, and
/// its Suggest row stands under the tabs. Queries stay inside the window, because a tool
/// can be open in Properties too.
#[test]
fn layout_window_tool_editor() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(2);
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    h.state_mut().state.open_tool_in_library(&name);
    h.run_steps(3);
    let win = library_window(&h);
    let screen = h.ctx.content_rect();
    assert!(screen.contains_rect(win), "the window {win:?} stays on the screen {screen:?}");
    let node = h
        .query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tool library"))
        .unwrap_or_else(|| panic!("the Tool library window is not open"));
    let rect = |label: &str| {
        node.query_all_by_label(label)
            .next()
            .unwrap_or_else(|| panic!("the editor has no widget labelled {label:?}"))
            .rect()
    };
    // The editor takes the window, under a heading that names the tool; its
    // buttons stand in the window's footer.
    let heading = node
        .query_all_by_label(&name)
        .map(|n| n.rect())
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap_or_else(|| panic!("the window does not name {name}"));
    let (apply, close, dup) = (rect(frame::APPLY), rect(frame::CLOSE_EDITOR), rect(frame::DUPLICATE));
    let revert = rect(frame::REVERT);
    assert!(close.top() < rect("Diameter").top(), "the way back stands over the fields");
    assert!([revert, apply].iter().all(|r| r.left() >= dup.right() - 1.0), "the item actions, then the editor's buttons");
    let mut last: Option<(&str, f32)> = None;
    for a in [frame::BACK, "Diameter", "Apply"] {
        let r = rect(a);
        assert!(r.left() >= win.left() - 1.0 && r.right() <= win.right() + 1.0, "{a:?} {r:?} leaves the window {win:?} across");
        if let Some((prev, y)) = last {
            assert!(r.top() > y, "{a:?} (top {}) must be under {prev:?} (top {y})", r.top());
        }
        last = Some((a, r.top()));
    }
    // #3895: the assembly group follows the geometry rows in the Tool tab
    // (it may stand below the fold of the scroll area).
    let heading_of = |l: &str| node.get_by_role_and_label(egui::accesskit::Role::DisclosureTriangle, l).rect();
    let group = heading_of(crate::egui_app::tool_library_dialog::assembly_group::HEADING);
    assert!(group.top() > rect("Diameter").top(), "the assembly group {group:?} stands under the geometry rows");
    assert!(group.left() >= win.left() - 1.0 && group.right() <= win.right() + 1.0, "the group {group:?} keeps to the window's width");
    // #3930: the folded Body section follows the assembly group.
    let body = rect(crate::egui_app::tool_library_dialog::assembly_group::BODY);
    assert!(body.top() > group.top(), "the Body section {body:?} stands under the assembly group {group:?}");
    assert!(node.query_all_by_label("Import body…").next().is_none(), "the Body section starts folded");
    // #4336: Side (the default) comes before 3D, then the check boxes.
    // The Tool tab has a "Holder" and a "Flutes" row too: the toggles are
    // the check boxes of those names.
    let toggle = |l: &str| node.get_by_role_and_label(egui::accesskit::Role::CheckBox, l).rect();
    let (view, dims, holder) = (rect("Side"), toggle(preview::DIMS), toggle(preview::HOLDER));
    assert!(view.top() > heading.top(), "the preview {view:?} stands under the heading");
    assert!(view.left() > rect("Diameter").right(), "the preview {view:?} stands right of the rows");
    let three = rect("3D");
    assert!(three.left() > view.left() && dims.left() > three.left() && holder.left() > dims.left(), "Side, 3D, Dimensions, Holder on one row");
    // #4336: the Tool tab reads Name, Type, Tool number, then the CUTTER
    // group, the SHANK group and the assembly group, top to bottom.
    use crate::egui_app::tool_library_dialog::tool_tab::{CUTTER, NAME, SHANK};
    let mut prev: Option<(&str, f32)> = None;
    for l in [NAME, "Type", "Tool number", CUTTER, "Diameter", "Flute length", "Corner radius", "Flutes", "Helix angle", "Tool material", SHANK, "Shank diameter"] {
        let r = node
            .query_all_by_label(l)
            .map(|n| n.rect())
            .min_by(|a, b| a.left().total_cmp(&b.left()))
            .unwrap_or_else(|| panic!("the Tool tab has no {l:?}"));
        assert!(r.right() < view.left(), "{l:?} {r:?} stands in the rows, left of the preview");
        if let Some((p, y)) = prev {
            assert!(r.top() > y, "{l:?} (top {}) stands under {p:?} (top {y})", r.top());
        }
        prev = Some((l, r.top()));
    }
    // #4370: the Name row is a text field (Apply renames the tool).
    let name_field = node.query_all_by_role_and_label(egui::accesskit::Role::TextInput, NAME).next().map(|n| n.rect());
    assert!(name_field.is_some_and(|r| r.right() < view.left()), "the Name row has a text field in the rows: {name_field:?}");
    assert!(group.top() > rect("Shank diameter").top(), "the assembly group follows the SHANK group");
    // #3908: Flutes follows Holder on its row, or wraps under it.
    let flutes = toggle(preview::FLUTES);
    let beside = flutes.left() > holder.left() && flutes.top() < holder.bottom();
    assert!(beside || flutes.top() >= holder.bottom() - 1.0, "Flutes {flutes:?} follows Holder {holder:?}");
    let (cutting, details) = (rect(TAB), rect("Details"));
    assert!(cutting.top() > body.top() && details.top() > cutting.top(), "Holder, Cutting data {cutting:?}, Details {details:?}");
    // #6191: the editor's footer and toggles stay reachable in the window.
    super::fit_rule::assert_reachable(&mut h, "Tool editor", win, &[frame::APPLY, frame::REVERT, frame::CLOSE_EDITOR, frame::DUPLICATE, preview::FLUTES]);
    super::tool_library_editor::click_window_button(&mut h, TAB);
    let node = h
        .query_all_by_role(egui::accesskit::Role::Window)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tool library"))
        .unwrap_or_else(|| panic!("the Tool library window is not open"));
    let rect = |label: &str| {
        node.query_all_by_label(label)
            .next()
            .unwrap_or_else(|| panic!("the Recipes tab has no widget labelled {label:?}"))
            .rect()
    };
    // #4337 (U11): the explanation, then the table's columns, then the
    // three buttons on one row, then the units note - all above Apply.
    let line = |part: &str| {
        node.query_by_label_contains(part)
            .unwrap_or_else(|| panic!("the Recipes tab has no line with {part:?}"))
            .rect()
    };
    let (tab, explain) = (rect(TAB), line("One recipe for each work material."));
    let (material, rpm, stepdown) = (rect("Material"), rect("Spindle rpm"), rect("Stepdown"));
    let (add, suggest, copy, units) = (rect(ADD), rect(SUGGEST), rect(COPY), line("Units: feed"));
    assert!(tab.top() < explain.top() && explain.bottom() <= material.top() + 1.0, "the explanation {explain:?} heads the table {material:?}");
    assert!(material.left() < rpm.left() && rpm.left() < stepdown.left(), "Material, Spindle rpm, Stepdown read left to right");
    assert!(add.top() > material.bottom(), "the buttons {add:?} follow the table");
    // #4453, #4456: the surface speed and chip load inputs stand under
    // their table row (above the buttons), the surface speed left of the
    // chip load.
    let vc_fz = |what: &str| {
        node.query_all_by_label_contains(what)
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::SpinButton)
            .unwrap_or_else(|| panic!("the Recipes tab has no {what:?} input"))
            .rect()
    };
    let (vc, fz) = (vc_fz(crate::egui_app::tool_library_dialog::recipes_speeds::VC), vc_fz(crate::egui_app::tool_library_dialog::recipes_speeds::FZ));
    assert!(vc.top() > rpm.bottom() && vc.bottom() <= add.top() + 1.0, "the surface speed {vc:?} stands under the table head, above the buttons");
    assert!(vc.right() <= fz.left(), "the surface speed {vc:?} then the chip load {fz:?}");
    assert!(add.right() <= suggest.left() + 1.0, "Add {add:?} then Suggest {suggest:?}");
    assert!(copy.top() >= suggest.top() - 2.0, "Copy {copy:?} follows Suggest, on its row or under it");
    assert!(units.top() > copy.top(), "the units note {units:?} follows the buttons");
    super::fit_rule::assert_reachable(&mut h, "Tool editor, Recipes tab", win, &[ADD, SUGGEST, COPY, frame::APPLY]);
}

/// Flow v2 slice 34b: the Holders page on the shared scaffold: the search
/// heads the rows, the detail card stands right of them, and the item actions
/// and Close stand under both.
#[test]
fn layout_window_holders() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(2);
    super::tool_library_editor::click_window_button(&mut h, HOLDERS_PAGE);
    super::tool_library_holders_ui::filter_to_holder(&mut h);
    super::tool_library_editor::click_window_button(&mut h, "BT40 ER32");
    assert_window_layout(&h, "Tool library", &[HOLDERS_PAGE, holders::SEARCH, "Used by"]);
    let win = library_window(&h);
    let node = super::tool_library_editor::library_window(&h);
    let rect = |l: &str| node.query_all_by_label(l).next().unwrap_or_else(|| panic!("no {l:?} in the window")).rect();
    let (search, name, taper) = (rect(holders::SEARCH), rect("Name"), rect("Spindle taper"));
    assert!(search.bottom() < name.top(), "the search heads the table");
    assert!(taper.left() > rect("Used by").right(), "the card {taper:?} stands right of the table");
    use crate::egui_app::tool_library_dialog::item_actions::{DUPLICATE, MORE};
    super::fit_rule::assert_reachable(&mut h, "Holders", win, &[DUPLICATE, MORE, frame::CLOSE, holder_view::DIMS]);
}

/// #4338 (U12): the holder form of a user holder. The way back and the
/// name head it; the fields stand left of the drawing, the taper above
/// the clamp above the shape; the footer has Apply, Revert and Duplicate
/// below the fields, in the window.
#[test]
fn layout_window_holder_form() {
    use crate::egui_app::tool_library_dialog::holder_form;
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(2);
    super::tool_library_editor::click_window_button(&mut h, HOLDERS_PAGE);
    super::tool_library_editor::click_window_button(&mut h, crate::egui_app::tool_library_dialog::holder_shelf::NEW_HOLDER);
    let win = library_window(&h);
    let node = super::tool_library_editor::library_window(&h);
    let rect = |l: &str| node.query_all_by_label(l).next().unwrap_or_else(|| panic!("no {l:?} in the holder form")).rect();
    let (back, taper, clamp, nose) = (rect(frame::BACK), rect(holder_form::TAPER), rect(holder_form::CLAMP), rect(holder_form::NOSE));
    assert!(back.top() < taper.top() && taper.top() < clamp.top() && clamp.top() < nose.top(), "back, taper, clamp, shape from the top");
    let scale = rect("to scale · mm");
    assert!(scale.left() > nose.right(), "the drawing {scale:?} stands right of the fields {nose:?}");
    let (apply, revert, dup) = (rect(frame::APPLY), rect(frame::REVERT), rect(frame::DUPLICATE));
    assert!(dup.right() <= revert.left() && revert.right() <= apply.left(), "Duplicate, Revert, Apply from the left");
    assert!(apply.top() > nose.bottom(), "the footer stands below the fields");
    assert!(win.expand(1.0).contains_rect(scale), "{scale:?} stays in the window {win:?}");
    super::fit_rule::assert_reachable(&mut h, "Holder form", win, &[frame::APPLY, frame::REVERT, frame::DUPLICATE, holder_form::NOSE]);
}

/// #3898 (U7): the "My library" source. The component groups stand left
/// of the rows; (#4335) the list's search box and the buttons of a picked
/// row head the rows; the document's component table follows them.
#[test]
fn layout_window_my_library() {
    use crate::egui_app::tool_library_dialog::components;
    let _g = snapshot_guard();
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(2);
    super::tool_library_components::open_components(&mut h);
    use crate::egui_app::tool_library_dialog::item_actions::COMPONENTS;
    assert_window_layout(&h, "Tool library", &[COMPONENTS.trim_end_matches('…'), components::ADD, components::DOCUMENT]);
    let win = library_window(&h);
    let node = super::tool_library_editor::library_window(&h);
    let rect = |l: &str| node.query_all_by_label(l).next().unwrap_or_else(|| panic!("no {l:?} in the window")).rect();
    let (all, filter, add, doc) = (rect(components::ALL), rect(components::SEARCH), rect(components::ADD), rect(components::DOCUMENT));
    assert!(all.right() < filter.left(), "the group column {all:?} stands left of the rows {filter:?}");
    assert!(filter.top() < add.top(), "the filter heads the buttons");
    assert!(add.top() < doc.top(), "the document's table follows the library rows");
    super::fit_rule::assert_reachable(&mut h, "My library", win, &[components::ADD]);
}

/// Owner, 21 Dec: the window has a Close button at the right end of its
/// footer, as the Machines window has, and it closes the window.
#[test]
fn the_footer_close_closes_the_tool_library() {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    let win = library_window(&h);
    let in_footer = |r: egui::Rect| win.contains_rect(r) && win.right() - r.right() < 40.0 && win.bottom() - r.bottom() < 40.0;
    h.query_all_by_role_and_label(egui::accesskit::Role::Button, frame::CLOSE).find(|n| in_footer(n.rect())).expect("the footer's Close").click();
    h.run_steps(3);
    let open = h.query_all_by_role(egui::accesskit::Role::Window).any(|n| n.accesskit_node().label().as_deref() == Some("Tool library"));
    assert!(!open, "closed");
}
