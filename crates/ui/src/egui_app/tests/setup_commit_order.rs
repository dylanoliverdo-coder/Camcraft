//! A committed page field lands in the setup and the document that it was
//! typed in, also when the same frame queued a switch of the setup or of the
//! document before the page committed.
//! Provenance: our own page law over the real shell.

use super::*;
use camcraft_app::{model, setup};
use crate::state::StockEdit;

type Rig = Harness<'static, (State, bool)>;

/// One frame: the `switch` is queued first (as a click of the same frame
/// does), then the page settles its edit; then the commands run.
fn frame_with(state: State, switch: impl Fn(&mut State) + 'static) -> Rig {
    let mut h = Harness::builder().with_size(Vec2::new(400.0, 300.0)).build_ui_state(
        move |ui, (st, done): &mut (State, bool)| {
            if !*done {
                *done = true;
                switch(st);
                crate::egui_app::setup_commit::settle(ui, st, ui.max_rect());
            }
        },
        (state, false),
    );
    h.run_steps(2);
    h.state_mut().0.drain_actions();
    h
}

fn two_setups() -> State {
    let mut st = State::new();
    st.pending.push_back(CommandKind::NewDocument);
    st.pending.push_back(CommandKind::AddSetup { carry: false });
    st.pending.push_back(CommandKind::ActivateSetup(Some("Setup1".into())));
    st.drain_actions();
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup1"), "the draft is typed in setup 1");
    st
}

fn to_setup2(st: &mut State) {
    st.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
}

fn zero_x(st: &State, name: &str) -> Option<f64> {
    let e = setup::wcs_entity(&st.world, Some(name))?;
    model::transform_of(&st.world, &e).map(|l| l.pos.x)
}

#[test]
fn a_work_zero_typed_in_setup_1_lands_there_when_setup_2_opens_in_the_frame() {
    let mut st = two_setups();
    st.wcs_ui.x = 7.0;
    st.wcs_ui.edited = true;
    let h = frame_with(st, to_setup2);
    let st = &h.state().0;
    assert_eq!(zero_x(st, "Setup1"), Some(7.0), "setup 1 has the 7");
    assert_eq!(zero_x(st, "Setup2"), None, "setup 2 has none");
    assert_eq!(setup::active(&st.world).as_deref(), Some("Setup2"), "and the switch still happened");
}

#[test]
fn a_stock_typed_in_setup_1_lands_there_when_setup_2_opens_in_the_frame() {
    let mut st = two_setups();
    st.stock_ui.edit = Some(StockEdit::Pose);
    let h = frame_with(st, to_setup2);
    let st = &h.state().0;
    assert!(setup::stock_entity(&st.world, Some("Setup1")).is_some(), "setup 1 has the stock");
    assert!(setup::stock_entity(&st.world, Some("Setup2")).is_none(), "setup 2 has none");
}

#[test]
fn a_work_zero_typed_in_one_document_lands_there_when_another_opens_in_the_frame() {
    let mut st = two_setups();
    let first = st.document_id();
    st.new_document();
    let second = st.document_id();
    assert_ne!(second, first);
    assert!(st.activate_document(first));
    st.wcs_ui.x = 7.0;
    st.wcs_ui.edited = true;
    let mut h = frame_with(st, move |st| st.pending.push_back(CommandKind::ActivateDocument(second)));
    let st = &mut h.state_mut().0;
    assert_eq!(st.document_id(), second, "the switch happened");
    assert_eq!(zero_x(st, "Setup1"), None, "the other document has none");
    assert!(st.activate_document(first));
    assert_eq!(zero_x(st, "Setup1"), Some(7.0), "the first document has the 7");
}
