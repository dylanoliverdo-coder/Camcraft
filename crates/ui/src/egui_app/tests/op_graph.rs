//! #7534: the "Operation graph" panel. It is a debug card: View > Debug
//! lists it at all times (#9758, no setting) and the row opens a normal dock panel that can be resized,
//! floated and docked at the bottom like the other panels. A selected 2D
//! Pocket shows its eight nodes, each "not available" while no provider
//! reads the kernel; reading never changes the document.
//! Provenance: our own tests over our own pane; no vendor material.

use camcraft_app::operation::stage_trace::{NoStages, POCKET_NODES, StageProvider, StageReading, StageResult};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::dialog_tests::{opened, pocket};
use crate::egui_app::layout::{self, ViewRow};
use crate::egui_app::operation_graph::{self, ROW};
use crate::state::Panel;

fn graph_harness(state: crate::state::State) -> Harness<'static, crate::state::State> {
    Harness::builder()
        .with_size(Vec2::new(1400.0, 500.0))
        .build_ui_state(|ui, st: &mut crate::state::State| operation_graph::body(ui, st, &NoStages), state)
}

/// Open View > Panels and press the row `label`.
fn panels_row(h: &mut Harness<'static, ShellUi>, label: &str) {
    super::menu_acts::pick_panel(h, label);
}

fn open_with_setting() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run_steps(2);
    panels_row(&mut h, ROW);
    h
}

#[test]
fn the_panel_is_a_row_of_the_panels_list() {
    assert!(layout::ROWS.contains(&ViewRow::Panel(Panel::OperationGraph)), "View > Panels has the row");
    assert_eq!(layout::row_label(ViewRow::Panel(Panel::OperationGraph)), ROW);
    assert_eq!(Tab::OperationGraph.title(), ROW, "the card title is the row label");
    assert!(workspace::closeable(&Tab::OperationGraph), "a normal panel: it closes, floats and folds");
}

fn checked_or_listed(h: &Harness<'static, ShellUi>, label: &str) -> bool {
    h.query_all_by_role_and_label(Role::CheckBox, label).count() > 0
}

#[test]
fn closed_by_default_the_panel_is_not_built_and_is_listed() {
    let mut h = shell_harness();
    h.run_steps(2);
    assert!(!operation_graph::built(&h.state().state));
    assert!(h.query_by_label(operation_graph::NOTE).is_none(), "no panel body");
    super::view_menu::open(&mut h);
    assert!(checked_or_listed(&h, ROW), "the View menu lists the card at all times");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
}

#[test]
fn the_view_row_opens_a_dock_panel_with_no_visit_to_the_settings() {
    let mut h = shell_harness();
    h.run_steps(2);
    panels_row(&mut h, ROW);
    assert!(h.state().dock.is_open(&Tab::OperationGraph), "the row opens the panel in the dock");
    assert!(h.state().state.panels_open.operation_graph, "the checkmark follows the dock");
    assert!(operation_graph::built(&h.state().state));
    assert!(h.query_by_label(operation_graph::NOTE).is_some(), "the body draws in the card");
    assert!(h.state().state.pending.is_empty(), "the panel queues no command");
}

#[test]
fn the_panel_resizes_floats_and_docks_at_the_bottom() {
    let mut h = open_with_setting();
    // #7534: it opens below the view; a column of its own is a drag away.
    h.state_mut().dock.close(&Tab::OperationGraph);
    h.state_mut().dock.split_pane(&Tab::Properties, crate::egui_app::workspace::Side::Below, 0.5, Tab::OperationGraph);
    h.run_steps(3);
    let before = h.state().dock.rect_of(&Tab::OperationGraph).expect("laid out in the dock");
    h.state_mut().dock.set_width(&Tab::OperationGraph, before.width() + 120.0);
    h.run_steps(3);
    let wider = h.state().dock.rect_of(&Tab::OperationGraph).expect("still laid out");
    assert!(wider.width() > before.width() + 60.0, "the column resizes: {before:?} -> {wider:?}");
    // The test hooks open a closed panel at the given place (as a drag of
    // its card does); the panel engine refuses nothing for this kind.
    h.state_mut().dock.close(&Tab::OperationGraph);
    h.state_mut().dock.float(Tab::OperationGraph, None);
    h.run_steps(3);
    assert!(h.state().dock.is_open(&Tab::OperationGraph));
    assert_eq!(h.state().dock.floats().len(), 1, "the panel floats in a card of its own");
    h.state_mut().dock.close(&Tab::OperationGraph);
    h.state_mut().dock.place_bottom(Tab::OperationGraph);
    h.run_steps(3);
    assert!(h.state().dock.floats().is_empty(), "docked again");
    let bottom = h.state().dock.rect_of(&Tab::OperationGraph).expect("docked at the bottom");
    let view = h.state().dock.rect_of(&Tab::Viewport).expect("viewport");
    assert!(bottom.top() >= view.bottom() - 1.0, "under the view: {bottom:?} vs {view:?}");
}

#[test]
fn the_view_row_closes_an_open_panel_and_opens_it_again() {
    let mut h = open_with_setting();
    panels_row(&mut h, ROW);
    assert!(!h.state().dock.is_open(&Tab::OperationGraph), "the same row closes it");
    panels_row(&mut h, ROW);
    assert!(h.state().dock.is_open(&Tab::OperationGraph));
    assert!(h.state().state.panels_open.operation_graph, "the check follows the card");
}

#[test]
fn a_selected_pocket_shows_each_node_as_not_available_and_changes_nothing() {
    let state = opened(pocket(camcraft_app::machining3d::Entry3D::Plunge));
    let before = camcraft_app::project::save_text(&state.world).expect("project text");
    let mut h = graph_harness(state);
    h.run_steps(3);
    for (name, _) in POCKET_NODES {
        assert!(h.query_by_label(name).is_some(), "node {name} is drawn");
    }
    assert_eq!(h.query_all_by_label("not available").count(), POCKET_NODES.len(), "every node, never a pass");
    assert!(h.query_by_label_contains("refused").is_none());
    assert_eq!(camcraft_app::project::save_text(&h.state().world).expect("project text"), before, "read-only");
    assert!(h.state().pending.is_empty());
}

struct Refuses;
impl StageProvider for Refuses {
    fn read(&self, _w: &flecs_ecs::prelude::World, _op: &str, node: &str) -> Option<StageReading> {
        (node == "Depth cuts").then(|| StageReading {
            input: "3 guides".into(),
            output: String::new(),
            result: StageResult::Refused("the load limit cannot hold".into()),
        })
    }
}

#[test]
fn a_refused_stage_shows_its_reason_in_the_pane() {
    let state = opened(pocket(camcraft_app::machining3d::Entry3D::Plunge));
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 500.0))
        .build_ui_state(|ui, st: &mut crate::state::State| operation_graph::body(ui, st, &Refuses), state);
    h.run_steps(3);
    assert!(h.query_by_label("refused: the load limit cannot hold").is_some());
    assert_eq!(h.query_all_by_label("not available").count(), POCKET_NODES.len() - 1, "only the other nodes");
}

#[test]
fn no_selection_says_what_to_pick() {
    let state = crate::state::State::new();
    let mut h = graph_harness(state);
    h.run_steps(2);
    assert!(h.query_by_label("Select a 2D Pocket in the browser.").is_some());
}

#[test]
fn the_grid_puts_inputs_first_and_each_stage_after_its_source() {
    let trace = camcraft_app::operation::stage_trace::stage_trace(
        &opened(pocket(camcraft_app::machining3d::Entry3D::Plunge)).world,
        "Op",
        &NoStages,
    )
    .expect("pocket graph");
    let g = operation_graph::grid(&trace);
    assert_eq!(g.len(), trace.nodes.len());
    for &(from, to) in &trace.wires {
        assert!(g[from].0 < g[to].0, "wire {from}->{to} runs left to right");
    }
    assert_eq!((g[0].0, g[1].0), (0, 0), "the two inputs stand in the first column");
}
