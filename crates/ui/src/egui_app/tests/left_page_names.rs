//! The operation page was left for another page. What it showed last stays for
//! the view, but it is not the open page: no click writes into its operation,
//! and an undo behind it is what everything reads.
//! Gate map: covers ui::state_sync, ui::interact, ui::edge_pick,
//! ui::geo_pick_toggle, ui::box_pick and ui::state_ai.
//! Provenance: our own page law; no vendor material.

use camcraft_app::operation::GeoSel;

use super::*;
use crate::interact::Mods;

type H = Harness<'static, ShellUi>;
type Way = fn(&mut H);

fn st(h: &mut H) -> &mut crate::state::State {
    &mut h.state_mut().state
}

fn source(h: &H) -> Vec<GeoSel> {
    let w = &h.state().state.world;
    match model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("Contour1").src {
        SrcRef::Selection(items) => items,
        other => panic!("{other:?}"),
    }
}

/// Contour1 was open; the Stock page is now.
fn left(mode: GeoPick) -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::target(st(&mut h), UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    crate::actions::target(st(&mut h), UiTarget::Stock);
    st(&mut h).geo_pick = mode;
    h.run_steps(3);
    assert_eq!(h.state().state.pane_target(), UiTarget::Stock);
    h
}

fn center(h: &H) -> [f32; 2] {
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
}

fn an_edge(h: &H) -> GeoSel {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Block").expect("the block");
    let id = camcraft_app::geometry::feature::chains(&model::features_of(w, &e).expect("features")).first().expect("an edge").id;
    GeoSel { entity: "Block".into(), feature: camcraft_app::operation::FeatureSel::Chain(id) }
}

#[test]
fn a_click_in_the_view_does_not_write_into_a_page_that_was_left() {
    let ways: [(&str, Way); 7] = [
        ("a double-click on an edge", |h| { let e = an_edge(h); crate::edge_pick::queue_edge_pick(st(h), e, Mods { double: true, ..Default::default() }) }),
        ("an edge with the command key", |h| { let e = an_edge(h); crate::edge_pick::queue_edge_pick(st(h), e, Mods { command: true, ..Default::default() }) }),
        ("a click", |h| { let p = center(h); interact::pick_at(st(h), p, Mods::default()) }),
        ("a click with the command key", |h| { let p = center(h); interact::pick_at(st(h), p, Mods { command: true, ..Default::default() }) }),
        ("a double-click", |h| { let p = center(h); interact::pick_at(st(h), p, Mods { double: true, ..Default::default() }) }),
        ("select all", |h| crate::geo_pick_toggle::select_all(st(h))),
        ("a box", |h| {
            let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
            crate::box_pick::finish(st(h), [[x0 + 1.0, y0 + 1.0], [x1 - 1.0, y1 - 1.0]]);
        }),
    ];
    for mode in [GeoPick::Face, GeoPick::Edge] {
        for (what, way) in ways {
            let mut h = left(mode);
            assert!(!crate::box_pick::armed_plain(&h.state().state), "no box starts beside the Stock page");
            let (was, done) = (source(&h), h.state().state.history.done_len());
            way(&mut h);
            h.run_steps(3);
            let s = &h.state().state;
            assert_eq!((source(&h), s.history.done_len()), (was, done), "{what}, {mode:?}: {}", s.status);
        }
    }
}

/// The assistant is told of the operation whose page is open, and of no other.
#[test]
fn a_left_page_is_not_the_active_operation_of_the_assistant() {
    let mut h = left(GeoPick::Face);
    let of = |h: &H| h.state().state.selection_context().active_operation;
    assert_eq!(of(&h), None);
    crate::actions::target(st(&mut h), UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    assert_eq!(of(&h).as_deref(), Some("Contour1"));
}

/// An undo behind the page: what is read of the operation is the document.
#[test]
fn an_undo_behind_a_left_page_reaches_its_mirror() {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::target(st(&mut h), UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    let was = h.state().state.op_ui.params.clone();
    let OpParams::Contour { stock_to_leave, .. } = &mut st(&mut h).op_ui.params else { panic!("a contour") };
    *stock_to_leave = 0.25;
    crate::actions::target(st(&mut h), UiTarget::Stock);
    h.run_steps(4);
    assert_ne!(h.state().state.op_ui.params, was, "{}", h.state().state.status);
    st(&mut h).pending.push_back(CommandKind::Undo);
    h.run_steps(4);
    let s = &h.state().state;
    assert_eq!((s.pane_target(), &s.op_ui.params), (UiTarget::Stock, &was), "{}", s.status);
    assert!(!s.has_page_edits() && s.op_page.left.is_empty());
}

/// Beside another page the Geometry tab of the operation locks nothing: there is
/// no such tab to open, and a click takes the model.
#[test]
fn a_left_page_does_not_lock_the_view() {
    let mut h = shell_harness();
    h.run_steps(2);
    let s = st(&mut h);
    crate::actions::target(s, UiTarget::Operation("Contour1".into()));
    s.op_groups.show_only(camcraft_app::operation::OpType::Contour, super::super::op_tabs::SEC_PASSES);
    s.op_tab = super::super::op_tabs::SEC_PASSES;
    h.run_steps(3);
    assert!(interact::op_pick_locked(&h.state().state));
    crate::actions::target(st(&mut h), UiTarget::Stock);
    st(&mut h).geo_pick = GeoPick::Model;
    h.run_steps(3);
    let p = center(&h);
    interact::pick_at(st(&mut h), p, Mods::default());
    let said = h.state().state.status.to_string();
    assert!(!said.contains("picking is off"), "{said}");
    h.run_steps(3);
    assert_eq!(h.state().state.pane_target(), UiTarget::Stock, "the page stays");
    // Undo is the document's: the click belongs to no open operation.
    let n = h.state().state.history.done_len();
    st(&mut h).pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len() + 1, n, "{}", h.state().state.status);
}
