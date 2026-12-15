//! #6443: the real path of the field rows - the search field, a typed
//! query and Enter - on the whole shell. A pick opens the section, focuses
//! the row and leaves the draft equal to the stored operation (Apply stays
//! dark).
//! Provenance: our own tests over our own egui shell; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable};

use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{KindInfo, OpType};

use crate::egui_app::dialog_tests::{opened, pocket};
use crate::egui_app::layout::field_find;
use crate::egui_app::op_tabs::{SEC_HEIGHTS, SEC_PASSES};
use crate::egui_app::test_harness::Harness;
use crate::egui_app::tests::{ShellUi, frame};

type H = Harness<'static, ShellUi>;

/// The shell with an operation open on Passes; its draft is retyped to `ty`.
fn shell(ty: OpType) -> H {
    let mut state = opened(pocket(Entry3D::Plunge));
    if ty != OpType::Pocket {
        // The open operation is a Pocket; retyping a Pocket to a Pocket would reseed the draft.
        let k = KindInfo::ALL.iter().position(|k| k.ty == ty).expect("the kind");
        state.op_ui.params = crate::operations::retype(&state.op_ui.params, k);
    }
    state.op_tab = SEC_PASSES;
    let mut sh = ShellUi::blank();
    sh.state = state;
    let mut h = Harness::builder().with_size(egui::Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h
}

/// Type `text` into the command search and press Enter on its first row.
fn search_enter(h: &mut H, text: &str) {
    let view = &mut h.state_mut().state.ribbon_view;
    view.open_search();
    view.search = text.to_owned();
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(5);
}

fn focused(h: &H) -> Option<(Role, String)> {
    let out = std::cell::RefCell::new(None);
    let _ = h
        .query_all_by(|n| {
            if n.is_focused() {
                *out.borrow_mut() = Some((n.role(), n.value().unwrap_or_default()));
            }
            false
        })
        .count();
    out.into_inner()
}

fn draft(h: &H) -> String {
    format!("{:?}", h.state().state.op_ui.params)
}

#[test]
fn enter_on_stepdown_opens_heights_focuses_it_and_changes_nothing() {
    let mut h = shell(OpType::Pocket);
    let before = draft(&h);
    search_enter(&mut h, "Stepdown");
    let st = &h.state().state;
    assert_eq!(st.op_tab, SEC_HEIGHTS);
    assert_eq!(focused(&h), Some((Role::SpinButton, "1.0".to_owned())), "the Stepdown field has the focus");
    assert_eq!(draft(&h), before, "the draft is as it was");
    let live = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("the op");
    assert_eq!(format!("{:?}", live.params), draft(&h), "the draft equals the stored operation");
    // Apply reads "a numeric field has the focus" as a pending edit (op_page
    // actions: `numeric::editing`), so it lights while Stepdown has the
    // focus and goes dark again when the focus leaves. The draft is the
    // stored operation all the time (asserted above).
    let (pending_empty, tab) = (st.pending.is_empty(), st.op_tab);
    assert!(pending_empty && tab == SEC_HEIGHTS);
    let apply_dark = |h: &H| h.get_by_role_and_label(Role::Button, "Apply").accesskit_node().is_disabled();
    assert!(!apply_dark(&h), "Apply lights while the focused field may hold an edit");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(apply_dark(&h), "Apply is dark again once the focus leaves");
    assert_eq!(draft(&h), before, "and the draft is still as it was");
    assert!(h.state().state.pending.is_empty(), "a pick queues no command");
    assert_eq!(field_find::open_requests(&h.ctx), 0, "the request is used up");
}

#[test]
fn enter_on_a_face_opens_heights_and_shows_the_staged_depths_choice() {
    let mut h = shell(OpType::Face);
    let before = draft(&h);
    search_enter(&mut h, "Stepdown");
    assert_eq!(h.state().state.op_tab, SEC_HEIGHTS);
    assert!(h.query_by_label_contains("Stage down to Cut Z").is_some(), "the staged-depths choice shows");
    assert_eq!(draft(&h), before);
    h.run_steps(8);
    assert_eq!(field_find::open_requests(&h.ctx), 0, "an unused request is dropped");
}

#[test]
fn enter_on_break_through_works_on_drill_bore_and_thread() {
    for ty in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let mut h = shell(ty);
        let before = draft(&h);
        search_enter(&mut h, "break-through");
        assert_eq!(h.state().state.op_tab, SEC_HEIGHTS, "{ty:?}");
        assert!(h.query_all_by_label_contains("Break-through").next().is_some(), "{ty:?}: the row shows");
        assert!(focused(&h).is_some_and(|(r, _)| matches!(r, Role::CheckBox | Role::SpinButton)), "{ty:?}: the control has the focus");
        assert_eq!(draft(&h), before, "{ty:?}: the draft is as it was");
    }
}
