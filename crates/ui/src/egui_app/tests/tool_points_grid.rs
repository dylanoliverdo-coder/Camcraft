//! #5960: the tool shape editor's points (the holder profile and the
//! cutter) are kit grid rows - a value typed into a cell lands in the
//! draft (no command), bad text is refused by the cell's name and changes
//! nothing, Apply takes a value still being typed (or refuses it by name),
//! a degenerate outline typed in the cells is still refused by the outline
//! check, the "+" and the remove button of a row insert and remove a point
//! (greyed in Parametric), and the actions stay reachable at 1280 x 720.
//! Gate map: covers ui::egui_app::tool_profile_page, ui::egui_app::tool_cutter_page.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use super::super::*;
use crate::egui_app::tool_profile_page::points;
use crate::state::ErrorScope;
use camcraft_app::spun::SpunPoint;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

const TOOL: &str = "EM-0600-4FL";
type H = Harness<'static, ShellUi>;

/// The shape window's Profile tab, its holder outline (or its cutter) in
/// Custom.
fn custom(cutter: bool) -> H {
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.ui_target = UiTarget::Tool(TOOL.into());
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, TOOL);
    h.run_steps(2);
    h.get_by_label("Profile").click();
    h.run_steps(2);
    if cutter {
        h.get_by_label("Draw cutter").click();
        h.run_steps(2);
    }
    h.get_by_label("Custom").click();
    h.run_steps(2);
    h
}

fn drafted(h: &H) -> Vec<SpunPoint> {
    h.state().state.tool_profile_ui.points.clone()
}

fn drawn(h: &H) -> Option<Vec<SpunPoint>> {
    let st = &h.state().state;
    model::find_by_name(&st.world, TOOL)
        .and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
        .and_then(|b| b.spun)
        .map(|s| s.points().to_vec())
}

/// The accessible name of point `k`'s cell in column `col` (the kit
/// names a cell "{column}, {row}").
fn cell(col: usize, k: usize) -> String {
    let head = [points::HEIGHT_HEAD, points::RADIUS_HEAD, points::ARC_HEAD][col.saturating_sub(1).min(2)];
    format!("{head}, {}", points::row_key(k))
}

/// Open point `k`'s cell (1 height, 2 radius, 3 arc) of grid `id` as a
/// double-click does and type `text` into it (no Enter).
fn start_typing(h: &mut H, id: &str, k: usize, col: usize, text: &str) {
    let ctx = h.ctx.clone();
    points::open_cell(&ctx, id, k, col, String::new());
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, &cell(col, k)).type_text(text);
    h.run_steps(1);
}

/// [`start_typing`], then Enter.
fn type_into(h: &mut H, id: &str, k: usize, col: usize, text: &str) {
    start_typing(h, id, k, col, text);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

fn shows_text(h: &H, text: &str) -> bool {
    super::super::structural::painted(h).into_iter().any(|(t, _)| t.contains(text))
}

#[test]
fn a_value_typed_into_a_profile_cell_lands_in_the_draft_and_bad_text_is_refused_by_name() {
    let mut h = custom(false);
    let mut want = drafted(&h);
    type_into(&mut h, points::PROFILE, 2, 2, "17.5");
    want[1].r = 17.5;
    assert_eq!(drafted(&h), want, "the typed radius lands in the draft");
    assert!(h.state().state.pending.is_empty() && drawn(&h).is_none(), "a typed value is no command; Apply profile is");
    type_into(&mut h, points::PROFILE, 2, 1, "abc");
    assert!(shows_text(&h, "Point 2 height: \"abc\" is not a length in mm"), "the refusal names the cell");
    assert_eq!(drafted(&h), want, "a refused value changes nothing");
    // One step past main's range (any finite length) is refused by name.
    type_into(&mut h, points::PROFILE, 2, 3, "1e309");
    assert!(shows_text(&h, "Point 2 arc must be a finite length in mm"), "a length past the largest is refused by name");
    assert_eq!(drafted(&h), want, "and changes nothing");
}

#[test]
fn apply_profile_takes_a_value_still_being_typed_or_refuses_it_by_name() {
    let mut h = custom(false);
    start_typing(&mut h, points::PROFILE, 2, 2, "abc");
    h.get_by_label("Apply profile").click();
    h.run_steps(2);
    let msg = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned).unwrap_or_default();
    assert!(msg.contains("profile not changed") && msg.contains("Point 2 radius"), "{msg}");
    assert!(drawn(&h).is_none(), "a refused value lands nothing");
    type_into(&mut h, points::PROFILE, 3, 2, "25");
    start_typing(&mut h, points::PROFILE, 2, 2, "25");
    h.get_by_label("Apply profile").click();
    h.run_steps(3);
    let landed = drawn(&h).unwrap_or_else(|| panic!("the drawn holder landed: {:?}", h.state().state.error_for(ErrorScope::Tool)));
    assert_eq!((landed[1].r, landed[2].r), (25.0, 25.0), "the value being typed lands with Apply profile");
}

#[test]
fn a_degenerate_outline_typed_into_the_cells_is_still_refused() {
    let mut h = custom(false);
    let n = drafted(&h).len();
    type_into(&mut h, points::PROFILE, n, 2, "5");
    assert!(h.query_all_by_label_contains("must end on the axis").next().is_some(), "the live refusal names it");
    h.get_by_label("Apply profile").click();
    h.run_steps(3);
    assert!(drawn(&h).is_none(), "nothing lands");
    assert!(h.query_all_by_label_contains("holder profile not set").next().is_some(), "Apply refuses by name");
}

#[test]
fn the_plus_and_the_bin_of_a_row_insert_and_remove_a_point_and_are_greyed_in_parametric() {
    let mut h = custom(false);
    let n = drafted(&h).len();
    assert!(h.query_by_label(&points::insert_label(n)).is_none(), "the last point has no \"+\"");
    h.get_by_label(&points::insert_label(1)).click();
    h.run_steps(2);
    assert_eq!(drafted(&h).len(), n + 1, "\"+\" inserts a point");
    h.get_by_label(&points::remove_label(2)).click();
    h.run_steps(2);
    assert_eq!(drafted(&h).len(), n, "the bin removes it");
    h.get_by_label("Parametric").click();
    h.run_steps(2);
    for name in [points::insert_label(1), points::remove_label(1)] {
        assert!(h.get_by_label(&name).accesskit_node().is_disabled(), "{name} is greyed in Parametric");
    }
}

#[test]
fn a_value_typed_into_a_cutter_cell_lands_in_the_cutter_draft() {
    let mut h = custom(true);
    let mut want = h.state().state.tool_cutter_ui.points.clone();
    type_into(&mut h, points::CUTTER, 2, 3, "2");
    want[1].arc = 2.0;
    assert_eq!(h.state().state.tool_cutter_ui.points, want, "the typed arc lands in the cutter draft");
    start_typing(&mut h, points::CUTTER, 2, 1, "x");
    h.get_by_label("Apply cutter").click();
    h.run_steps(2);
    let msg = h.state().state.error_for(ErrorScope::Tool).map(str::to_owned).unwrap_or_default();
    assert!(msg.contains("cutter not changed") && msg.contains("Point 2 height"), "{msg}");
}

#[test]
fn the_profile_and_cutter_actions_are_reachable_at_the_minimum_window() {
    let mut h = custom(false);
    super::super::fit_rule::reachable_at_min_window(&mut h, "tool profile points", super::super::fit_rule::Room::Screen, &["Apply profile", "Parametric", "Custom"]);
    let mut h = custom(true);
    super::super::fit_rule::reachable_at_min_window(&mut h, "tool cutter points", super::super::fit_rule::Room::Screen, &["Apply cutter", "Parametric", "Custom"]);
}

/// Replace the holder draft as a tool switch, undo or a reload does:
/// points 2 and 3 at radius 25 (a valid outline that differs).
fn replace_draft(h: &mut H) {
    let mut next = drafted(h);
    next[1].r = 25.0;
    next[2].r = 25.0;
    h.state_mut().state.tool_profile_ui.points = next;
    h.run_steps(2);
}

#[test]
fn an_open_cell_never_lands_its_text_on_a_replaced_draft() {
    let mut h = custom(false);
    start_typing(&mut h, points::PROFILE, 2, 2, "33");
    replace_draft(&mut h);
    h.get_by_label("Apply profile").click();
    h.run_steps(3);
    let landed = drawn(&h).unwrap_or_else(|| panic!("the new draft landed: {:?}", h.state().state.error_for(ErrorScope::Tool)));
    assert_eq!((landed[1].r, landed[2].r), (25.0, 25.0), "the text typed for the old draft is dropped, not put on the new draft's point 2");
}

#[test]
fn a_refusal_of_a_replaced_draft_is_dropped_and_never_blocks_apply() {
    let mut h = custom(false);
    type_into(&mut h, points::PROFILE, 2, 1, "abc");
    assert!(points::refused(&h.ctx, points::PROFILE).is_some(), "the refusal stands");
    replace_draft(&mut h);
    assert_eq!(points::refused(&h.ctx, points::PROFILE), None, "a new draft drops the old reason");
    h.get_by_label("Apply profile").click();
    h.run_steps(3);
    assert!(drawn(&h).is_some(), "Apply is not blocked by the old reason: {:?}", h.state().state.error_for(ErrorScope::Tool));
    // The cutter's grid follows its draft the same way.
    let mut h = custom(true);
    type_into(&mut h, points::CUTTER, 2, 1, "x");
    assert!(points::refused(&h.ctx, points::CUTTER).is_some());
    h.state_mut().state.tool_cutter_ui.points[1].arc = 1.0;
    h.run_steps(2);
    assert_eq!(points::refused(&h.ctx, points::CUTTER), None, "a new cutter draft drops the old reason");
}
