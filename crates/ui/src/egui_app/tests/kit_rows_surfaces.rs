//! #5960: the read-only lists on the SolidCraft kit rows (`kit_rows`):
//! the Post dialog's Operations tab, the tool library's holder rows (by
//! taper, folding) and its component rows. A pick is view state or
//! opens a view; none lands or queues a command.
//! Gate map: covers ui::egui_app::kit_rows, ui::egui_app::post_dialog_tabs,
//! ui::egui_app::tool_library_dialog.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::tool_library_components::{lib_dir, open_library, pick, shell};
use super::tool_library_editor::{H, library_window};
use super::tool_library_holders_ui::{filter_to_holder, open_holders};
use super::tool_library_mockup::HOLDER;
use super::*;
use super::tool_library_editor::click_window_button;
use crate::egui_app::post_dialog::PostDialogTab;
use crate::egui_app::post_dialog_tabs::{OPS_HEADS, status_word};
use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, component_edit, components, holders, list};
use crate::state::ComponentGroup;
use camcraft_app::operation::OpStatus;

fn enter(h: &mut H) {
    h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(3);
}

fn calm(h: &H) -> (usize, bool) {
    let st = &h.state().state;
    (st.history.done_len(), st.pending.is_empty())
}

/// The Operations tab lists each operation as a kit row named by the
/// operation, under its heads.
#[test]
fn the_post_operations_tab_lists_each_operation_as_a_kit_row() {
    let mut h = shell_harness();
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(2);
    match h.state_mut().state.post_dialog.as_mut() {
        Some(d) => d.tab = PostDialogTab::Operations,
        None => panic!("the Post dialog is open"),
    }
    h.run_steps(3);
    for head in OPS_HEADS {
        assert!(h.query_all_by_label(head).next().is_some(), "the head {head:?} shows");
    }
    assert!(h.query_by_role_and_label(Role::Button, "Contour1").is_some(), "the seeded operation is a kit row");
    // The seeded operation's cells: no setup of its own, its kind, its path
    // (#6123: the seed's shank hits hold the post, so it is not "Ready").
    for cell in ["Default", "2D Contour", "Post refused"] {
        assert!(h.query_all_by_label(cell).next().is_some(), "the row reads {cell:?}");
    }
    // A row picks nothing: Enter on it lands no command and keeps the tab.
    let before = calm(&h);
    h.get_by_role_and_label(Role::Button, "Contour1").focus();
    h.run_steps(2);
    enter(&mut h);
    assert_eq!(calm(&h), before, "Enter on a Post row lands no command");
    let tab = h.state().state.post_dialog.as_ref().map(|d| d.tab);
    assert_eq!(tab, Some(PostDialogTab::Operations), "the dialog stays open on its tab");
}

/// Each status has its own word, and a suppressed operation says
/// Suppressed whatever its path.
#[test]
fn each_operation_status_has_its_own_word() {
    let arms = [(OpStatus::Ok, "Ready"), (OpStatus::Stale, "Stale"), (OpStatus::Never, "Ungenerated"), (OpStatus::Failed, "Failed")];
    for (status, word) in arms {
        assert_eq!(status_word(false, status), word);
        assert_eq!(status_word(true, status), "Suppressed", "a suppressed {word} operation");
    }
}

/// The taper heading of the mounted machine's taper says so; another
/// taper and the straight shanks do not.
#[test]
fn the_machine_taper_heading_is_marked() {
    assert_eq!(holders::taper_label("BT40", Some("bt40")), "BT40 (the machine's taper)");
    assert_eq!(holders::taper_label("CAT40", Some("bt40")), "CAT40");
    assert_eq!(holders::taper_label("", Some("bt40")), holders::STRAIGHT);
    assert_eq!(holders::taper_label("BT40", None), "BT40");
}

/// A shell whose document holds the user holder copied from `HOLDER`,
/// with the window back on the Holders list.
fn with_user_holder(test: &str) -> (std::path::PathBuf, H) {
    let dir = lib_dir(test);
    let mut h = shell(&dir);
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(2);
    click_window_button(&mut h, HOLDERS_PAGE);
    h.state_mut().state.open_holder_in_library(Some(HOLDER));
    h.run_steps(2);
    click_window_button(&mut h, holders::COPY);
    click_window_button(&mut h, component_edit::BACK);
    h.state_mut().state.open_holder_in_library(None);
    h.run_steps(2);
    (dir, h)
}

/// The kit rows named exactly `name`, top first (a name cell is a
/// narrower button of the same name).
fn rows_top_first<'a>(h: &'a H, name: &'a str) -> Vec<egui_kittest::Node<'a>> {
    let all: Vec<_> = library_window(h).query_all_by(move |n| n.role() == Role::Button && n.label().as_deref() == Some(name)).collect();
    let widest = all.iter().map(|n| n.rect().width()).fold(0.0_f32, f32::max);
    let mut rows: Vec<_> = all.into_iter().filter(|n| n.rect().width() >= widest - 1.0).collect();
    rows.sort_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    rows
}

/// Enter on a user holder row (the list above the library) opens it in
/// the component editor, as a click on its name did.
#[test]
fn enter_on_a_user_holder_row_opens_the_component_editor() {
    let (dir, mut h) = with_user_holder("kit-rows-user");
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.component_edit.is_none()), "no editor is open");
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.holders.filter = HOLDER.to_owned();
    }
    h.run_steps(3);
    let before = calm(&h);
    let rows = rows_top_first(&h, HOLDER);
    assert_eq!(rows.len(), 2, "the user holder and the library holder each have a row");
    rows[0].focus();
    h.run_steps(2);
    enter(&mut h);
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.component_edit.is_some()), "the user holder opens in the component editor");
    assert_eq!(calm(&h), before, "opening the editor lands no command");
    let _ = std::fs::remove_dir_all(&dir);
}

/// "My library" reads Built-in and the in-document mark on a library row
/// the document holds, and "-" for a document row no tool uses; Enter on
/// that document row picks it for the document buttons.
#[test]
fn the_component_cells_read_and_enter_on_a_document_row_picks_it() {
    let dir = lib_dir("kit-rows-doc");
    let mut h = shell(&dir);
    open_library(&mut h);
    // Add the built-in holder to the document (one command), so its
    // library row has the in-document mark.
    pick(&mut h, "builtin:holder:BT40 ER32");
    click_window_button(&mut h, components::ADD);
    let has = |h: &H, label: &str| library_window(h).query_all_by_label(label).next().is_some();
    assert!(has(&h, "Built-in"), "a built-in part says so");
    assert!(has(&h, list::IN_DOCUMENT), "the library row the document holds has the mark");
    assert!(has(&h, "-"), "a document row that no tool uses says -");
    // Only the document rows keep the holder: the library shows inserts.
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.components.group = Some(ComponentGroup::Inserts);
    }
    h.run_steps(3);
    let before = calm(&h);
    let rows = rows_top_first(&h, HOLDER);
    assert_eq!(rows.len(), 1, "only the document row is named {HOLDER}");
    rows[0].focus();
    h.run_steps(2);
    enter(&mut h);
    let picked = h.state().state.tool_library.as_ref().and_then(|v| v.components.doc_selected.clone());
    assert_eq!(picked.as_deref(), Some("builtin:holder:BT40 ER32"), "the document row is picked");
    assert_eq!(calm(&h), before, "a pick lands no command");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A taper's heading folds its holders and opens them again; the fold is
/// view state.
#[test]
fn a_taper_heading_folds_its_holders() {
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    let before = calm(&h);
    let has = |h: &H, label: &str| library_window(h).query_all_by_label(label).next().is_some();
    assert!(has(&h, "CAT40 ER32"), "the CAT40 holders show");
    fold(&mut h, "CAT40");
    assert!(!has(&h, "CAT40 ER32"), "the folded taper hides its holders");
    assert!(has(&h, "BT30 ER20"), "another taper keeps its holders");
    fold(&mut h, "CAT40");
    assert!(has(&h, "CAT40 ER32"), "the taper opens again");
    assert_eq!(calm(&h), before, "a fold lands no command and queues none");
}

/// Enter on the focused holder row opens the holder view, as a click does.
#[test]
fn enter_on_a_focused_holder_row_opens_it() {
    let mut h = shell_harness();
    h.run_steps(2);
    open_holders(&mut h);
    filter_to_holder(&mut h);
    let before = calm(&h);
    library_window(&h).get_by_role_and_label(Role::Button, HOLDER).focus();
    h.run_steps(2);
    enter(&mut h);
    let open = h.state().state.tool_library.as_ref().and_then(|v| v.holders.open.clone());
    assert_eq!(open.as_deref(), Some(HOLDER), "the holder view is open");
    assert_eq!(calm(&h), before, "opening a holder lands no command");
}

/// Focus a taper heading (it may be below the fold of the list) and
/// press Enter on it.
fn fold(h: &mut H, taper: &str) {
    library_window(h).get_by_role_and_label(Role::DisclosureTriangle, taper).focus();
    h.run_steps(2);
    enter(h);
}

/// The kit row whose name starts with `name`: the widest such button (a
/// name cell is clickable too). Its name is "name (id)" when two library
/// parts share the name.
fn row_named<'a>(h: &'a H, name: &'a str) -> egui_kittest::Node<'a> {
    library_window(h)
        .query_all_by(move |n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with(name)))
        .max_by(|a, b| a.rect().width().total_cmp(&b.rect().width()))
        .unwrap_or_else(|| panic!("a kit row is named {name:?}"))
}

/// Enter on a focused library component row picks it (the buttons then
/// act on it); the pick is view state.
#[test]
fn enter_on_a_focused_component_row_picks_it() {
    let dir = lib_dir("kit-rows");
    let mut h = shell(&dir);
    open_library(&mut h);
    let before = calm(&h);
    row_named(&h, "BT40 ER32").focus();
    h.run_steps(2);
    enter(&mut h);
    let picked = h.state().state.tool_library.as_ref().and_then(|v| v.components.selected.clone());
    assert_eq!(picked.as_deref(), Some("builtin:holder:BT40 ER32"), "the row is picked");
    assert_eq!(row_named(&h, "BT40 ER32").accesskit_node().is_selected(), Some(true), "the picked row is the kit's selected row");
    assert_eq!(calm(&h), before, "a pick lands no command");
    let _ = std::fs::remove_dir_all(&dir);
}
