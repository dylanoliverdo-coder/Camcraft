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

use camcraft_app::component::{ComponentKind, CuttingItem, ToolComponent};
use camcraft_app::component_geometry::ComponentGeometry;
use camcraft_app::component_library::{LibraryComponent, store};
use camcraft_app::connection_code::ConnectionCode;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::WorkMaterial;
use egui::accesskit::Role;

use super::tool_library_components::{lib_dir, shell};
use super::tool_library_editor::{H, draft, library_window, open_in_window, two_tools};
use super::tool_library_mockup::seeded_in_holder;
use camcraft_app::model;
use super::tool_library_recipes::{mill, set_material};
use super::*;
use crate::egui_app::tool_library_dialog::rail::{DOCUMENT, LIBRARY};
use crate::egui_app::tool_library_dialog::recipes_speeds::{FZ, VC};
use crate::egui_app::tool_library_dialog::recipes_tab::TAB;
use crate::state::ToolSource;

const MINE: &str = "my-own-cutter";

/// A library with one user tool (a solid tool on a plain shank).
fn library_with_a_tool(test: &str) -> H {
    let dir = lib_dir(test);
    let Some((_, base)) = camcraft_app::tools::catalog().into_iter().next() else {
        panic!("the catalog has a tool");
    };
    let mcs = ConnectionCode::Cylindrical { d: base.shank_d };
    let kind = ComponentKind::CuttingItem(CuttingItem::Solid { tool: Box::new(base), mcs });
    let Ok(component) = ToolComponent::new(MINE, MINE, kind) else {
        panic!("a solid tool component");
    };
    if let Err(e) = store::put(&store::library_path(&dir), LibraryComponent::new(component, ComponentGeometry::default())) {
        panic!("library file: {e}");
    }
    shell(&dir)
}

fn click(h: &mut H, label: &str) {
    library_window(h).get_by_role_and_label(Role::Button, label).click();
    h.run_steps(3);
}

/// The rail under an open tool has the groups "Document" and "My library".
/// A tool of the document opens in the editor; a library tool opens the
/// My library list with that row picked (where Add to document is).
#[test]
fn the_rail_groups_the_document_and_the_library_tools() {
    let mut h = library_with_a_tool("4457-rail-groups");
    let (a, _) = two_tools(&mut h);
    open_in_window(&mut h, &a);
    let win = library_window(&h);
    let doc = win.get_by_label(DOCUMENT).rect();
    let lib = win.get_by_label(LIBRARY).rect();
    let mine = win.get_by_role_and_label(Role::Button, MINE).rect();
    assert!(doc.top() < lib.top() && lib.top() < mine.top(), "Document {doc:?}, then My library {lib:?}, then its tool {mine:?}");
    click(&mut h, MINE);
    let v = h.state().state.tool_library.as_ref();
    assert!(v.is_some_and(|v| v.editor.is_none() && v.source == ToolSource::Library), "the My library list shows");
    assert_eq!(v.and_then(|v| v.components.selected.as_deref()), Some(MINE), "the library tool is picked");
    assert!(h.state().state.pending.is_empty(), "a click queues no command");
}

/// A switch to another tool keeps a draft with unapplied edits and says so.
#[test]
fn the_rail_keeps_an_unapplied_draft_on_a_switch() {
    let mut h = library_with_a_tool("4457-rail-draft");
    let (a, b) = two_tools(&mut h);
    open_in_window(&mut h, &a);
    let typed = draft(&mut h).diameter + 0.5;
    draft(&mut h).diameter = typed;
    h.run_steps(2);
    click(&mut h, &b);
    assert_eq!(draft(&mut h).name, a, "the editor stays on {a}");
    assert!((draft(&mut h).diameter - typed).abs() < 1e-9, "the typed diameter stays");
    assert!(h.state().state.error_for(crate::state::ErrorScope::Tool).is_some_and(|m| m.contains("Apply or Cancel")), "the refusal says what to do");
    click(&mut h, crate::egui_app::tool_library_dialog::frame::APPLY);
    click(&mut h, &b);
    assert_eq!(draft(&mut h).name, b, "after Apply the rail opens {b}");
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

/// A tool in a library holder reads "holder x gauge" in the list.
#[test]
fn a_row_with_a_holder_reads_holder_x_gauge() {
    use crate::egui_app::tool_library_dialog::list;
    let mut h = shell_harness();
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(2);
    h.state_mut().state.close_tool_in_library();
    h.run_steps(3);
    let st = &h.state().state;
    let Some(r) = model::find_by_name(&st.world, &name)
        .and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
        .and_then(|b| b.library)
    else {
        panic!("{name} is in a library holder");
    };
    let text = format!("{} x {}", r.entry, list::compact(r.gauge_len + r.projection, st.units()));
    assert!(library_window(&h).query_all_by_label(&text).next().is_some(), "the list reads {text:?}");
}

/// At a docked screen width the list's Recipes head and the holder table's
/// Used by head stay inside the window (no horizontal scroll to reach
/// them).
#[test]
fn the_docked_lists_keep_their_last_columns_in_the_window() {
    use crate::egui_app::tool_library_dialog::{HOLDERS_PAGE, list::RECIPES};
    let _g = snapshot_guard();
    let mut h = Harness::builder().with_size(egui::Vec2::new(1440.0, 900.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Tools").click();
    h.run_steps(3);
    let win = library_window(&h).rect();
    let recipes = library_window(&h).get_by_label(RECIPES).rect();
    assert!(win.expand(1.0).contains_rect(recipes), "the Recipes head {recipes:?} is in the window {win:?}");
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
