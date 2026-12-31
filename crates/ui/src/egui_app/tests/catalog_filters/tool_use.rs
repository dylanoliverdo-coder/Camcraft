//! Flow v2 slice 38 (#7636): the tool library opened for an operation, through
//! the real shell: "Choose from library…" on the Tool field shows only the
//! kinds that the operation takes and says how many it hides; "Use for" puts
//! the tool into the page's draft and closes; in a document without a tool an
//! operation button leads to the same window, and the tool and the operation
//! are one undo step.
//! Gate map: covers ui::state_tool_use, ui::egui_app::tool_library_dialog and
//! ui::egui_app::op_page.
//! Provenance: our own tests over our own window; no HSMWorks material
//! involved.

use camcraft_app::operation::{KindInfo, OpType};
use camcraft_app::{model, stock::StockShape};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;
use crate::egui_app::op_page::CHOOSE;
use crate::egui_app::panes::{Cmd, follow_gate};
use crate::state::{CommandKind, ToolSource, ToolUse, UiTarget};

pub(super) type H = Harness<'static, ShellUi>;

#[path = "tool_use_ways.rs"]
mod ways;

pub(super) fn kind(ty: OpType) -> usize {
    KindInfo::ALL.iter().position(|k| k.ty == ty).expect("a kind of the table")
}

pub(super) fn select(h: &mut H, name: &str) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.library.browse.source = 0;
        v.shelf.library.browse.open = Some((0..12).collect());
        v.shelf.library.selected = Some(name.to_owned());
    }
    h.run_steps(3);
}

pub(super) fn press(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(4);
}

/// The seeded operation's page, with the library opened from its Tool field.
fn from_the_page() -> H {
    choose_on_the_page(shell_harness())
}

fn choose_on_the_page(mut h: H) -> H {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    // #5502: the Tool group is folded on the first show.
    if h.query_by_role_and_label(Role::Button, CHOOSE).is_none() {
        h.get_by_label("Tool group").click();
        h.run_steps(4);
    }
    let door = h.get_by_role_and_label(Role::Button, CHOOSE);
    door.scroll_to_me();
    h.run_steps(6);
    press(&mut h, CHOOSE);
    h
}

#[test]
fn the_tool_field_opens_the_library_for_its_operation() {
    let h = from_the_page();
    let st = &h.state().state;
    let v = st.tool_library.as_ref().expect("the window is open");
    assert_eq!(v.target, Some(ToolUse::Operation("Contour1".into())));
    assert!(v.source == ToolSource::Catalog && v.shelf.fits);
    let info = st.tool_use().expect("the operation").0;
    let view = st.tool_list.shelf.view();
    let shown: Vec<_> = view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.name.clone())).collect();
    for (name, tool) in camcraft_app::tools::catalog() {
        if shown.iter().any(|n| n == name) {
            assert!(info.accepts(tool.kind), "{name} is no tool for {}", info.label);
        }
    }
    assert!(!shown.is_empty() && view.count.contains("do not fit"), "what it hides is said: {}", view.count);
    assert!(h.query_all_by_label("Tool library - Contour1").next().is_some(), "the window names the operation");
}

#[test]
fn use_for_adds_the_tool_and_puts_it_into_the_draft() {
    let mut h = from_the_page();
    let done = h.state().state.history.done_len();
    let stored = |h: &H| model::find_by_name(&h.state().state.world, "Contour1").and_then(|e| model::operation_of(&h.state().state.world, &e)).map(|o| o.tool);
    let before = stored(&h);
    select(&mut h, "EM-1000-4FL");
    press(&mut h, "Use for Contour1");
    let st = &h.state().state;
    assert!(st.tool_library.is_none(), "it closes");
    assert_eq!(st.op_ui.tool, "EM-1000-4FL", "the page's draft has the tool");
    assert_eq!(stored(&h), before, "the operation waits for Apply");
    assert_eq!(st.history.done_len(), done + 1, "the tool is one undo step");
}

#[test]
fn a_tool_of_another_kind_cannot_be_used() {
    let mut h = from_the_page();
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.fits = false;
    }
    select(&mut h, "DR-0600");
    assert!(h.get_by_role_and_label(Role::Button, "Use for Contour1").accesskit_node().is_disabled());
    assert!(h.query_all_by_label_contains("does not cut with this kind of tool").next().is_some(), "the reason stands beside it");
}

/// A document with stock and no tool.
fn blank() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::blank());
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, pos: [0.0, 0.0, 0.0], yaw_deg: 0.0 });
    h.run_steps(4);
    h
}

#[test]
fn an_operation_button_without_a_tool_gives_the_tool_and_the_operation_in_one_undo_step() {
    let mut h = blank();
    assert!(h.state().state.tool_names().is_empty());
    let face = kind(OpType::Face);
    follow_gate(Cmd::Create(face), &mut h.state_mut().state);
    h.run_steps(3);
    let words = format!("Use for a new {}", KindInfo::ALL[face].label);
    let done = h.state().state.history.done_len();
    select(&mut h, "EM-1000-4FL");
    press(&mut h, &words);
    let st = &h.state().state;
    let ops = |st: &crate::state::State| camcraft_app::setup::operation_order(&st.world).len();
    assert_eq!((st.tool_names(), ops(st)), (vec!["EM-1000-4FL".to_owned()], 1), "{}", st.status);
    assert_eq!(st.history.done_len(), done + 1, "one undo step");
    assert!(matches!(&st.ui_target, UiTarget::Operation(_)) && st.tool_library.is_none(), "its page is open");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.tool_names().is_empty() && ops(st) == 0, "undo takes both away");
}

/// The operation is refused: the tool does not stay behind.
#[test]
fn a_refused_operation_leaves_no_tool() {
    let mut h = blank();
    let st = &mut h.state_mut().state;
    let drill = kind(OpType::Drill);
    let (name, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("catalog");
    st.choose_tool_for(ToolUse::New(drill));
    let done = st.history.done_len();
    let add = Some(Box::new(CommandKind::AddCatalogTool { name: name.to_owned(), tool }));
    st.pending.push_back(CommandKind::UseTool { at: st.doc_version, to: ToolUse::New(drill), tool: name.to_owned(), add });
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.tool_names().is_empty(), "an end mill does not drill, and it is not left in the document");
    assert_eq!(st.history.done_len(), done);
    assert!(st.tool_library.is_some() && st.feedback.is_some(), "the window stays and the refusal is said: {}", st.status);
}

/// The choice was made against a document that another command changed since:
/// it is void, and the window stays for a new one.
#[test]
fn a_choice_from_before_a_change_of_the_document_is_void() {
    let mut h = from_the_page();
    let st = &mut h.state_mut().state;
    let (was, at) = (st.op_ui.tool.clone(), st.doc_version);
    let (name, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("catalog");
    let add = Some(Box::new(CommandKind::AddCatalogTool { name: name.to_owned(), tool }));
    st.pending.push_back(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    st.drain_actions();
    let done = st.history.done_len();
    st.pending.push_back(CommandKind::UseTool { at, to: ToolUse::Operation("Contour1".into()), tool: name.to_owned(), add });
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.status.contains("The document changed. Choose the tool again."), "{}", st.status);
    assert_eq!((st.op_ui.tool.as_str(), st.history.done_len()), (was.as_str(), done), "nothing moved");
    assert!(st.tool_library.is_some() && !st.tool_names().contains(&name.to_owned()));
}

#[test]
fn two_tools_of_one_name_need_a_choice() {
    let mut h = from_the_page();
    let name = "EM-0600-4FL";
    let st = &mut h.state_mut().state;
    let mut tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == name).expect("shipped").1;
    tool.diameter = 5.9;
    st.pending.push_back(CommandKind::ChangeTool { name: name.into(), tool });
    st.drain_actions();
    let read = |st: &crate::state::State, n: &str| model::find_by_name(&st.world, n).and_then(|e| model::tool_of(&st.world, &e)).expect("project tool").diameter;
    assert_eq!(read(st, name), 5.9);
    let done = st.history.done_len();
    select(&mut h, name);
    press(&mut h, "Use for Contour1");
    let st = &h.state().state;
    assert!(st.tool_library.is_some(), "choosing a 6 mm cutter silently accepted {} mm", read(st, &st.op_ui.tool));
    assert_eq!(st.history.done_len(), done);
    assert_eq!(h.query_all_by_label("Ø44 × 35 mm").count(), 2, "both cutters have a holder defined by dimensions");
    for value in ["5.900 mm", "6.000 mm"] {
        assert!(h.query_all_by_label(value).next().is_some(), "the choice shows {value}");
    }
    press(&mut h, "Add library tool");
    let st = &h.state().state;
    assert!(st.tool_library.is_none(), "{}", st.status);
    assert_eq!(read(st, name), 5.9);
    assert_ne!(st.op_ui.tool, name);
    assert_eq!(read(st, &st.op_ui.tool), 6.0);
    assert_eq!(st.history.done_len(), done + 1);
    assert_ne!(camcraft_app::tool_numbers::number_of(&st.world, name), camcraft_app::tool_numbers::number_of(&st.world, &st.op_ui.tool));
}

#[test]
fn the_project_choice_keeps_its_holder_and_makes_no_copy() {
    let mut h = from_the_page();
    let name = super::super::tool_library_mockup::seeded_in_holder(&mut h);
    let done = h.state().state.history.done_len();
    select(&mut h, &name);
    press(&mut h, "Use for Contour1");
    assert!(h.query_all_by_label_contains("BT40 ER32").next().is_some());
    press(&mut h, "Use project tool");
    let st = &h.state().state;
    assert!(st.tool_library.is_none(), "{}", st.status);
    assert_eq!(st.op_ui.tool, name);
    assert_eq!(st.history.done_len(), done);
    let e = model::find_by_name(&st.world, &name).expect("project tool");
    assert!(camcraft_app::tool_body::body_of(&st.world, &e).is_some());
}

#[test]
fn the_comparison_keeps_small_differences_and_cutting_limits_visible() {
    use crate::egui_app::tool_library_dialog::library_diff;
    use camcraft_app::{tool_cutting_rows::CuttingRow, units::Unit};
    let mut here = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("shipped").1;
    here.cutting = vec![CuttingRow::plain(None, 6000.0, 1000.0)];
    let mut lib = here.clone();
    lib.diameter = 6.0000001;
    lib.max_chip_load = Some(0.055);
    lib.cutting[0].stepdown = Some(1.25);
    // In inch the two diameters read the same, so they are shown as stored.
    for (unit, values) in [(Unit::Millimeters, ["6.0000001 mm", "0.055 mm", "1.25 mm"]), (Unit::Inches, ["6.0000001 mm", "0.002165 in", "0.049213 in"])] {
        let changes = library_diff::changes(&here, &lib, unit);
        for value in values {
            assert!(changes.iter().any(|r| r.library.contains(value) && r.here != r.library), "{changes:?}");
        }
    }
}

/// The recipes of a waterjet or a torch are cutting data too: one for each
/// material and thickness, and each that differs has its own row.
#[test]
fn the_comparison_shows_each_recipe_that_differs() {
    use crate::egui_app::tool_library_dialog::library_diff;
    use camcraft_app::{tool_cutting_rows::CuttingRow, units::Unit};
    use camcraft_app::waterjet_tools::{PierceMethod, WaterjetCutData};
    let recipe = |thickness: f64| {
        let cut = WaterjetCutData { thickness, kerf: 0.8, pierce_time: 1.0, abrasive_delay: 0.5, re_pierce_time: 1.5, pierce_method: PierceMethod::Stationary };
        CuttingRow { waterjet: Some(cut), ..CuttingRow::plain(Some(camcraft_app::tools::WorkMaterial::ALL[0]), 0.0, 400.0) }
    };
    let mut here = camcraft_app::tools::catalog().into_iter().next().expect("a tool").1;
    here.cutting = vec![recipe(3.0), recipe(10.0)];
    let mut lib = here.clone();
    let at = 1;
    lib.cutting[at].feed += 17.0;
    let feed = lib.cutting[at].feed.to_string();
    let changes = library_diff::changes(&here, &lib, Unit::Millimeters);
    assert!(changes.len() == 1 && changes[0].library.contains(&feed) && changes[0].what.ends_with(", 10 mm"), "{changes:?}");
    // Beside another difference it does not go without a word.
    lib.diameter += 0.1;
    let changes = library_diff::changes(&here, &lib, Unit::Millimeters);
    assert!(changes.len() == 2 && changes.iter().any(|r| r.library.contains(&feed)), "{changes:?}");
    // A recipe that one side does not have.
    here.cutting.remove(at);
    lib.diameter -= 0.1;
    let changes = library_diff::changes(&here, &lib, Unit::Millimeters);
    assert!(changes.iter().any(|r| r.here == "not stated" && r.library.contains(&feed)), "{changes:?}");
}
