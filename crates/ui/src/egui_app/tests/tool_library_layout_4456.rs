//! #4456 and #4457: the tool library's left lists and the layout fixes of
//! round 2 - the rail's "Document" and "My library" groups with the draft
//! guard on a switch, the Recipes table without the Unknown row while the
//! stock material has its own row, the Vc and fz fields under each row,
//! and the row drawing with its holder text. The named layout tests
//! (`layout_window_tool_library`, `layout_window_tool_editor`) hold the
//! positions.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree; no HSMWorks
//! material involved.

use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::WorkMaterial;
use egui::accesskit::Role;

use super::tool_library_editor::{H, draft, library_window, open_in_window, two_tools};
use super::tool_library_mockup::seeded_in_holder;
use super::tool_library_recipes::{mill, set_material};
use super::*;
use crate::egui_app::tool_library_dialog::recipes_speeds::{FZ, VC};
use crate::egui_app::tool_library_dialog::recipes_tab::TAB;

fn click(h: &mut H, label: &str) {
    library_window(h).get_by_role_and_label(Role::Button, label).click();
    h.run_steps(3);
}

/// Another tool never drops an unapplied draft: the edits that Apply lands are
/// applied when a door opens another one (V13).
#[test]
fn another_door_applies_the_draft_and_opens_its_tool() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (a, b) = two_tools(&mut h);
    open_in_window(&mut h, &a);
    let typed = draft(&mut h).diameter + 0.5;
    draft(&mut h).diameter = typed;
    let done = h.state().state.history.done_len();
    h.run_steps(2);
    crate::egui_app::tool_library_dialog::leave::open_tool(&mut h.state_mut().state, &b);
    h.run_steps(6);
    assert_eq!(draft(&mut h).name, b, "another door opens its tool");
    assert_eq!(h.state().state.history.done_len(), done + 1, "one undo step");
    assert!((super::tool_library_editor::tool(&h, &a).diameter - typed).abs() < 1e-9, "the typed diameter landed");
}

/// A refused edit keeps the editor open with the typed value.
#[test]
fn a_refused_edit_keeps_the_editor_open() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (a, b) = two_tools(&mut h);
    open_in_window(&mut h, &a);
    draft(&mut h).diameter = -1.0;
    let done = h.state().state.history.done_len();
    h.run_steps(2);
    use crate::egui_app::tool_library_dialog::{frame, leave};
    for to in [b.as_str(), frame::BACK] {
        if to == frame::BACK { click(&mut h, to) } else { leave::open_tool(&mut h.state_mut().state, to) }
        h.run_steps(6);
        assert_eq!(draft(&mut h).name, a, "{to}: the editor stays on {a}");
        assert!((draft(&mut h).diameter + 1.0).abs() < 1e-9, "{to}: the typed diameter stays");
        assert!(h.state().state.error_for(crate::state::ErrorScope::Tool).is_some(), "{to}: the refusal is said");
    }
    assert_eq!(h.state().state.history.done_len(), done);
    click(&mut h, crate::egui_app::tool_library_dialog::frame::REVERT);
    click(&mut h, crate::egui_app::tool_library_dialog::frame::CLOSE_EDITOR);
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.editor.is_none()), "after Revert it closes");
}

/// Opening and closing the editor without an edit changes nothing.
#[test]
fn a_look_at_a_tool_is_no_edit() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (a, b) = two_tools(&mut h);
    let done = h.state().state.history.done_len();
    for name in [&a, &b] {
        open_in_window(&mut h, name);
        click(&mut h, crate::egui_app::tool_library_dialog::frame::CLOSE_EDITOR);
    }
    assert_eq!(h.state().state.history.done_len(), done);
    assert!(h.state().state.pending.is_empty());
}

fn recipes_open(stock: Option<WorkMaterial>) -> (H, String) {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = mill(&mut h, vec![CuttingRow::plain(Some(WorkMaterial::Brass), 8000.0, 1200.0)]);
    set_material(&mut h, stock);
    open_in_window(&mut h, &name);
    super::tool_library_editor::click_window_button(&mut h, TAB);
    (h, name)
}

/// The Unknown row stays out of the table while the stock material has
/// its own row; without a stock row it is drawn.
#[test]
fn the_unknown_row_hides_while_the_stock_material_has_its_row() {
    let unknown = |h: &H| library_window(h).query_all_by_label("Unknown").count();
    let (named, _) = recipes_open(Some(WorkMaterial::Brass));
    assert_eq!(unknown(&named), 0, "Brass has its row: no Unknown row");
    let (unnamed, _) = recipes_open(None);
    assert!(unknown(&unnamed) > 0, "no stock row: the Unknown row is drawn");
}

/// Each drawn row has its Vc and fz fields; they stand under that row, in
/// the Spindle rpm and Feed columns.
#[test]
fn each_recipe_row_has_its_vc_and_fz_under_it() {
    let (h, _) = recipes_open(Some(WorkMaterial::Brass));
    let win = library_window(&h);
    let label = WorkMaterial::Brass.label();
    let vc = win.get_by_role_and_label(Role::SpinButton, &format!("{VC} ({label})")).rect();
    let fz = win.get_by_role_and_label(Role::SpinButton, &format!("{FZ} ({label})")).rect();
    let feed = win.query_all_by_role_and_label(Role::SpinButton, "Feed").map(|n| n.rect()).min_by(|a, b| a.top().total_cmp(&b.top()));
    let Some(feed) = feed else { panic!("the table has a Feed field") };
    // #6191: the "same row within 2 px" pin left.
    assert!(vc.top() > feed.bottom() - 1.0 && fz.top() > feed.bottom() - 1.0, "Vc {vc:?} and fz {fz:?} stand under the row {feed:?}");
    assert!(vc.left() < fz.left() && vc.right() <= fz.left() + 1.0, "Vc stands left of fz");
}

/// #5018: the material cell of a recipe row has no visible label of its
/// own; its accessible name is `Material` (#4617).
#[test]
fn each_recipe_row_material_combo_has_its_name() {
    let (h, _) = recipes_open(Some(WorkMaterial::Brass));
    let n = library_window(&h).query_all_by_role_and_label(Role::ComboBox, "Material").count();
    assert!(n >= 1, "the recipe table has a ComboBox named Material, found {n}");
}

/// At a docked screen width the list's State head and the holder table's
/// Used by head stay inside the window (no horizontal scroll to reach
/// them).
#[test]
fn the_docked_lists_keep_their_last_columns_in_the_window() {
    use crate::egui_app::tool_library_dialog::HOLDERS_PAGE;
    let _g = snapshot_guard();
    let mut h = Harness::builder().with_size(egui::Vec2::new(1440.0, 900.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(3);
    let win = library_window(&h).rect();
    let state = library_window(&h).get_by_role_and_label(Role::Button, "State").rect();
    assert!(win.expand(1.0).contains_rect(state), "the State head {state:?} is in the window {win:?}");
    super::tool_library_editor::click_window_button(&mut h, HOLDERS_PAGE);
    let used = library_window(&h).get_by_label("Used by").rect();
    assert!(win.expand(1.0).contains_rect(used), "the Used by head {used:?} is in the window {win:?}");
}

/// #4456: the short visible help of the editor, group by group, and the
/// Recipes tab's help line.
#[test]
fn the_editor_groups_have_a_visible_help_line() {
    use crate::egui_app::tool_library_dialog::{assembly_group, help};
    let mut h = shell_harness();
    h.run_steps(2);
    let (a, _) = two_tools(&mut h);
    open_in_window(&mut h, &a);
    for line in [help::CUTTER_HELP, help::SHANK_HELP, help::ASSEMBLY_HELP] {
        assert!(library_window(&h).query_all_by_label(line).next().is_some(), "the Tool tab shows {line:?}");
    }
    assert!(library_window(&h).query_all_by_label(assembly_group::HEADING).next().is_some());
    super::tool_library_editor::click_window_button(&mut h, TAB);
    assert!(library_window(&h).query_all_by_label(help::RECIPES_HELP).next().is_some(), "the Recipes tab shows its help");
}

/// #4456: an unapplied edit says what Apply does to the operations; after
/// Apply the operations that use the tool read stale, and the hint says so.
#[test]
fn an_edit_says_that_operations_need_regeneration() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    open_in_window(&mut h, &name);
    let has = |h: &H, part: &str| library_window(h).query_all_by_label_contains(part).next().is_some();
    assert!(!has(&h, "Apply changes this tool"), "a clean draft has no Apply hint");
    assert!(has(&h, "Regenerate all stale"), "the holder change left the operation stale: the hint says so");
    let typed = draft(&mut h).diameter + 0.5;
    draft(&mut h).diameter = typed;
    h.run_steps(2);
    assert!(has(&h, "Apply changes this tool."), "an unapplied edit says what Apply does");
}

/// Owner walk, 23 Dec: at 1366 x 768 the Holder section is one click away, and
/// the drawing stays in view beside it.
#[test]
fn a_jump_shows_the_holder_with_the_drawing_beside_it() {
    use crate::egui_app::tool_library_dialog::{assembly_group, frame, preview, tool_editor};
    use crate::state::ToolSection;
    let mut h = Harness::builder().with_size(egui::Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    open_in_window(&mut h, "EM-0600-4FL");
    let foot = |h: &H| library_window(h).get_by_role_and_label(Role::Button, frame::APPLY).rect().top();
    let combo = |h: &H| library_window(h).get_by_role_and_label(Role::ComboBox, assembly_group::HEADING).rect();
    assert!(combo(&h).bottom() > foot(&h), "it starts below the fold");
    let jump = tool_editor::go_to(ToolSection::Holder);
    let at = library_window(&h).get_by_role_and_label(Role::Button, &jump).rect();
    assert!(at.bottom() < foot(&h), "the button is in view: {at:?}");
    library_window(&h).get_by_role_and_label(Role::Button, &jump).click();
    h.run_steps(40);
    let (picker, view) = (combo(&h), library_window(&h).get_by_label(preview::DIMS).rect());
    // The card starts under the row with the way back.
    let top = library_window(&h).get_by_role_and_label(Role::Button, frame::BACK).rect().bottom();
    assert!(picker.top() > top && picker.bottom() < foot(&h), "the holder is in view: {picker:?}");
    assert!(view.top() > top && view.bottom() < foot(&h), "the drawing went along: {view:?}");
    assert!(picker.right() < view.left(), "beside each other: {picker:?} {view:?}");
    assert!(h.state().state.pending.is_empty(), "a jump queues no command");
}

/// A tool with a component stack: after the jump its table and the
/// drawing beside it are both in view at 1366 x 768.
#[test]
fn a_jump_shows_the_stack_table_with_the_drawing_beside_it() {
    use super::tool_library_components as parts;
    use crate::egui_app::tool_library_dialog::{frame, preview, stack, tool_editor};
    use crate::state::ToolSection;
    let mut h = Harness::builder().with_size(egui::Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    parts::shop(&mut h, true);
    open_in_window(&mut h, parts::A);
    let jump = tool_editor::go_to(ToolSection::Holder);
    library_window(&h).get_by_role_and_label(Role::Button, &jump).click();
    h.run_steps(40);
    // The card starts under the row with the way back.
    let top = library_window(&h).get_by_role_and_label(Role::Button, frame::BACK).rect().bottom();
    let foot = library_window(&h).get_by_role_and_label(Role::Button, frame::APPLY).rect().top();
    let view = library_window(&h).get_by_label(preview::DIMS).rect();
    let swap = library_window(&h).get_by_label(&stack::swap_label("fly-25")).rect();
    assert!(view.top() > top && swap.right() < view.left(), "the drawing is beside the table: {view:?} {swap:?}");
    assert!(swap.bottom() < foot, "the table is in view: {swap:?}, footer {foot}");
}

/// The words of the drawing stand apart: none covers another, with a library
/// holder and its name too.
#[test]
fn the_words_of_the_tool_drawing_do_not_touch() {
    for holder in [None, Some("BT30 ER20"), Some("BT40 ER32")] {
        let mut h = Harness::builder().with_size(egui::Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(2);
        open_in_window(&mut h, "EM-0600-4FL");
        if let Some(name) = holder {
            super::tool_library_assembly::pick(&mut h, name);
        }
        h.run_steps(3);
        let starts = ["gauge length ", "holder Ø ", "stick-out ", "shank Ø ", "flute ", "spindle nose"];
        let words: Vec<(String, egui::Rect)> = super::tool_shape_size::texts(&h)
            .into_iter()
            .filter(|(t, r, clip, _)| clip.intersects(*r) && t.len() < 40 && (starts.iter().any(|s| t.starts_with(s)) || Some(t.as_str()) == holder && r.left() > 900.0))
            .map(|(t, r, ..)| (t, r))
            .collect();
        assert!(words.iter().any(|(t, _)| t.starts_with("gauge length ")) && words.iter().any(|(t, _)| t.starts_with("holder Ø ")), "{words:?}");
        for (i, (a, ra)) in words.iter().enumerate() {
            for (b, rb) in &words[i + 1..] {
                assert!(!ra.expand2(egui::vec2(2.0, 0.0)).intersects(*rb), "{holder:?}: {a:?} {ra:?} touches {b:?} {rb:?}");
            }
        }
    }
}
