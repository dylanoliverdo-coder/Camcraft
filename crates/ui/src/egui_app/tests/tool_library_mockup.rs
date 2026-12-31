//! #3897 (U6 of #3663): the gaps between the tool library window and the
//! #3663 mock-up that U6 closes - the preview's Dimensions and Holder
//! toggles, a small cached drawing and a gauge length in each Document
//! row, the categories on the left of the list, and a window wide enough
//! for the Recipes table and the preview side by side. All of it is view
//! state: no toggle or pick queues a command.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests; no HSMWorks material involved.


use super::tool_library_editor::{H, click_window_button, library_window, open_in_window};
use super::*;
use crate::egui_app::tool_library_dialog::{self as dialog, preview, recipes_tab, side_view};

fn painted_texts(h: &H) -> Vec<String> {
    super::structural::painted(h).into_iter().map(|(t, _)| t).collect()
}

fn face(h: &H) -> crate::state::EditorFace {
    match h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()) {
        Some(e) => e.face,
        None => panic!("no tool is open in the tool library window"),
    }
}

/// The library holder the tests put the seeded tool in.
pub(super) const HOLDER: &str = "BT40 ER32";

/// Put the seeded tool in `HOLDER` (the Apply holder command); its name.
pub(super) fn seeded_in_holder(h: &mut H) -> String {
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    let cmd = CommandKind::SetToolHolder { name: name.clone(), entry: HOLDER.into(), gauge: None, projection: None };
    h.state_mut().state.pending.push_back(cmd);
    h.run_steps(2);
    let st = &h.state().state;
    let landed = model::find_by_name(&st.world, &name)
        .and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
        .and_then(|b| b.library)
        .map(|r| r.entry);
    assert_eq!(landed.as_deref(), Some(HOLDER), "the holder landed: {}", st.status);
    name
}

/// A shell as wide as a common desktop screen.
pub(super) fn wide_harness() -> H {
    Harness::builder().with_size(egui::Vec2::new(1920.0, 1080.0)).build_ui_state(frame, ShellUi::seeded())
}

#[test]
fn the_preview_toggles_hide_the_dimension_lines_and_the_holder() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    open_in_window(&mut h, &name);
    click_window_button(&mut h, "Side");
    let has = |h: &H, start: &str| painted_texts(h).iter().any(|t| t.starts_with(start));
    assert!(face(&h).dims && face(&h).holder, "both toggles start on");
    assert!(has(&h, "dimensions in") && has(&h, "holder Ø"), "the side view dimensions the holder: {:?}", painted_texts(&h));
    let done = h.state().state.history.done_len();
    library_window(&h).get_by_role_and_label(egui::accesskit::Role::CheckBox, preview::HOLDER).click();
    h.run_steps(2);
    assert!(!face(&h).holder, "the Holder toggle is off");
    assert!(has(&h, "dimensions in") && !has(&h, "holder Ø"), "no holder, no holder dimension");
    library_window(&h).get_by_label(preview::DIMS).click();
    h.run_steps(2);
    assert!(!has(&h, "dimensions in") && !has(&h, "stick-out"), "no dimension lines");
    // The 3D view takes the model without the holder.
    click_window_button(&mut h, "3D");
    let m = dialog::model::last().unwrap_or_else(|| panic!("the preview built a model"));
    assert!(m.bare.len() < m.mesh.len(), "the bare model leaves the holder out");
    let st = &h.state().state;
    assert_eq!(st.history.done_len(), done, "a toggle lands no command");
    assert!(st.pending.is_empty(), "and queues none");
}

/// Flow v2 slice 34a: the detail card shows the selected tool to scale, with
/// its holder and its gauge length; the drawing is built once.
#[test]
fn the_detail_card_draws_the_selected_tool_once_and_says_its_gauge_length() {
    let mut h = shell_harness();
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    crate::egui_app::tests::view_menu::open_tools(&mut h);
    h.run_steps(2);
    h.state_mut().state.close_tool_in_library();
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.document.selected = Some(name.clone());
    }
    h.run_steps(3);
    let st = &h.state().state;
    let r = model::find_by_name(&st.world, &name)
        .and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
        .and_then(|b| b.library)
        .unwrap_or_else(|| panic!("{name} is in a library holder"));
    let gauge = dialog::list::compact(r.gauge_len + r.projection, st.units());
    let held = format!("{HOLDER} x {gauge}");
    let gauge = format!("{gauge} mm");
    let has = |h: &H, words: &str| library_window(h).query_all_by_label(words).next().is_some();
    assert!(has(&h, &gauge) && has(&h, &held), "the card says the holder and the gauge length {gauge}");
    let (drawn, _) = side_view::drawn();
    let b = dialog::model::builds();
    h.run_steps(3);
    assert!(side_view::drawn().0 > drawn, "the card draws the tool");
    assert_eq!(dialog::model::builds(), b, "a still frame builds no drawing");
    let mut t = st_tool(&h, &name);
    t.diameter += 1.0;
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: name.clone(), tool: t });
    h.run_steps(3);
    let b1 = dialog::model::builds();
    assert_eq!(b1, b + 1, "a changed tool builds its drawing once");
    h.run_steps(3);
    assert_eq!(dialog::model::builds(), b1, "and then holds");
}

fn st_tool(h: &H, name: &str) -> camcraft_app::tools::Tool {
    super::tool_library_editor::tool(h, name)
}

/// The last column of the cutting data table needs no horizontal scroll at the
/// size of the window, and stands left of the drawing.
#[test]
fn the_cutting_data_table_fits_the_editor() {
    let mut h = wide_harness();
    h.run_steps(2);
    let Some(name) = h.state().state.tool_names().into_iter().next() else {
        panic!("the seeded document has a tool");
    };
    open_in_window(&mut h, &name);
    click_window_button(&mut h, recipes_tab::TAB);
    let win = library_window(&h).rect();
    // #4337: Stepover is the table's last column of numbers.
    let fz = "Stepover";
    let node = library_window(&h);
    let rect = |l: &str| node.query_all_by_label(l).next().unwrap_or_else(|| panic!("no {l:?} in the window")).rect();
    let head = rect(fz);
    assert!(head.right() <= win.right() - 16.0, "the {fz} column {head:?} stays in the window {win:?}");
    assert!(head.right() <= rect("3D").left(), "the {fz} column {head:?} stands left of the drawing");
}

/// A shell on a 960 px screen (the #3943 review): the window is narrower
/// than its full size, with the seeded tool in a holder and open in
/// the window's Side view.
fn narrow_side() -> H {
    let mut h = Harness::builder().with_size(egui::Vec2::new(960.0, 720.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    open_in_window(&mut h, &name);
    click_window_button(&mut h, "Side");
    h
}

/// The Side view paints the drawing on the next frames (not the early
/// return) and keeps at least `MIN_DRAW` for it; the size it drew.
fn draws(h: &mut H) -> egui::Vec2 {
    let (before, _) = side_view::drawn();
    h.run_steps(2);
    let (after, size) = side_view::drawn();
    assert!(after > before, "the Side view painted no drawing ({before} -> {after})");
    let least = side_view::MIN_DRAW - 0.5;
    assert!(size.x >= least && size.y >= least, "the drawing keeps {} px: {size:?}", side_view::MIN_DRAW);
    size
}

#[test]
fn the_side_view_draws_the_tool_on_a_960_px_screen() {
    let mut h = narrow_side();
    let win = library_window(&h).rect();
    assert!(win.width() < 960.0, "the window {win:?} is narrow");
    assert!(win.expand(1.0).contains_rect(library_window(&h).get_by_role_and_label(egui::accesskit::Role::CheckBox, preview::HOLDER).rect()), "the toggles stay in the window");
    draws(&mut h);
    // The layout rule: beside the rows, or under them on a narrow page.
    assert!(dialog::whole::columns(420.0, false).is_none(), "a narrow editor puts the drawing under the rows");
    for avail in [dialog::whole::BESIDE, 700.0, 1100.0] {
        let (rows, preview) = dialog::whole::columns(avail, false).expect("beside the rows");
        assert!(preview >= 320.0 && rows >= 300.0, "{avail}: rows {rows}, preview {preview}");
    }
    assert!(painted_texts(&h).iter().any(|t| t.starts_with("dimensions in")), "the dimension lines stay on");
}

#[test]
fn the_side_view_without_dimensions_takes_their_room_on_a_960_px_screen() {
    let mut h = narrow_side();
    let with = draws(&mut h);
    library_window(&h).get_by_label(preview::DIMS).click();
    h.run_steps(2);
    assert!(!face(&h).dims, "the Dimensions toggle is off");
    let without = draws(&mut h);
    assert!(without.x > with.x && without.y > with.y, "the drawing takes the dimension room: {with:?} -> {without:?}");
    assert!(h.state().state.pending.is_empty(), "a toggle queues no command");
}
