//! #4602: Pocket and Contour use the same checkbox without sharing operation drafts.
//! Provenance: Camcraft's shell harness and its Contour checkbox regression.

use camcraft_app::operation::{OpType, retype_params};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

use super::*;

const POCKET: &str = "Pocket1";
const CONTOUR: &str = "Contour1";
const CLIMB: &str = "Climb milling";

type H = Harness<'static, ShellUi>;

fn open_feeds(h: &mut H, name: &str) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(name.into()));
    h.run();
    // #5502: a Contour's Climb milling is in its Geometry group, open on
    // first show; a Pocket's is in its Tool group (flow slice 14).
    if name != CONTOUR {
        h.get_by_label("Tool group").click();
        h.run();
    }
    h.get_by_role_and_label(Role::CheckBox, CLIMB)
        .scroll_to_me();
    h.run();
}

fn pocket_feeds() -> H {
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    let entity = model::find_by_name(&st.world, CONTOUR).expect("seeded contour");
    let seed = model::operation_of(&st.world, &entity).expect("contour operation");
    st.pending.push_back(CommandKind::CreateOperation {
        name: POCKET.into(),
        tool: seed.tool,
        src: seed.src,
        params: retype_params(&seed.params, OpType::Pocket.ordinal()),
    });
    h.run();
    open_feeds(&mut h, POCKET);
    h
}

fn climb(params: &OpParams) -> bool {
    match params {
        OpParams::Pocket { climb, .. } | OpParams::Contour { climb, .. } => *climb,
        _ => panic!("expected a Pocket or Contour operation"),
    }
}

fn live_climb(h: &H, name: &str) -> bool {
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, name).expect("operation entity");
    let op = model::operation_of(&st.world, &entity).expect("operation");
    climb(&op.params)
}

#[test]
fn pocket_climb_milling_applies_once_and_undo_restores_the_original_value() {
    let mut h = pocket_feeds();
    let initial = live_climb(&h, POCKET);
    let contour = live_climb(&h, CONTOUR);
    let history_before = h.state().state.history.done_len();
    let checkbox = h.get_by_role_and_label(Role::CheckBox, CLIMB);
    assert!(!checkbox.accesskit_node().is_disabled());
    assert_eq!(climb(&h.state().state.op_ui.params), initial);

    h.get_by_role_and_label(Role::Label, CLIMB).click();
    h.run();
    assert_eq!(climb(&h.state().state.op_ui.params), !initial);
    h.get_by_role_and_label(Role::CheckBox, CLIMB).click();
    h.run();
    assert_eq!(climb(&h.state().state.op_ui.params), initial);

    h.get_by_role_and_label(Role::CheckBox, CLIMB).focus();
    h.run();
    assert!(h.get_by_role_and_label(Role::CheckBox, CLIMB).is_focused());
    h.key_press(Key::Space);
    h.run();
    assert_eq!(climb(&h.state().state.op_ui.params), !initial);
    let checkbox = h.get_by_role_and_label(Role::CheckBox, CLIMB);
    let toggled = if initial {
        Toggled::False
    } else {
        Toggled::True
    };
    assert_eq!(checkbox.accesskit_node().toggled(), Some(toggled));
    assert_eq!(
        live_climb(&h, POCKET),
        initial,
        "the edits stay in the draft"
    );
    assert_eq!(h.state().state.history.done_len(), history_before);

    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    assert_eq!(live_climb(&h, POCKET), !initial);
    assert_eq!(h.state().state.history.done_len(), history_before + 1);

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(live_climb(&h, POCKET), initial);
    assert_eq!(h.state().state.history.done_len(), history_before);

    open_feeds(&mut h, CONTOUR);
    assert_eq!(climb(&h.state().state.op_ui.params), contour);
    h.get_by_role_and_label(Role::Label, CLIMB).click();
    h.run();
    assert_eq!(climb(&h.state().state.op_ui.params), !contour);
    assert_eq!(live_climb(&h, CONTOUR), contour);
    assert_eq!(live_climb(&h, POCKET), initial);
}

#[test]
fn layout_page_pocket_feeds_climb_milling_is_reachable_at_1280x720() {
    // #6191: reachable at the minimum window, scroll allowed (was "fits").
    let mut h = pocket_feeds();
    use super::fit_rule::{Room, Which, reachable_at_min_window_as};
    reachable_at_min_window_as(&mut h, "Pocket feeds", Room::Leaf(Tab::Properties), Role::CheckBox, Which::Any, CLIMB);
    let caption = h.get_by_role_and_label(Role::Label, CLIMB).rect();
    let checkbox = h.get_by_role_and_label(Role::CheckBox, CLIMB).rect();
    assert!(
        caption.right() <= checkbox.left() && caption.y_range().contains(checkbox.center().y),
        "caption {caption:?} and checkbox {checkbox:?} must sit side by side on one row"
    );
}
