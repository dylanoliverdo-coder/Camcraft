//! The two steps that bring the window in step with the document: the subject (the
//! page and its pick) and the places of the page. In both orders they give the same
//! window, and neither can be left out.
//! Gate map: covers ui::state_follow, ui::state_subject, ui::op_draft.
//! Provenance: our own page law; no vendor material.

use camcraft_app::commands::{AlignPartToSetup, CreateOperation, CreateSetup, EditOperationLinks};
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::setup_turn::TurnPivot;

use super::live;
use super::new_source::places;
use super::open;
use super::turn_doors::drill;
use crate::state::{CommandKind, State, UiTarget};

/// What the window shows of the page: its target, the picks, the places, whether it
/// has edits, and the line.
type Window = (UiTarget, Vec<String>, Vec<(f64, f64)>, bool, String);

/// A change of the document, and its name.
type Change<'a> = (&'a str, &'a dyn Fn(&mut State));

/// The page of "Cut" with one hole taken off; then `change` in the document alone,
/// and the two steps.
fn window(change: impl Fn(&mut State), subject_first: bool) -> Window {
    let mut st = drill([(-15.0, -3.0), (15.0, 3.0)]);
    st.execute_edit(CreateSetup::new(&st.world, None, None).unwrap());
    st.drain_actions();
    open(&mut st, "Cut");
    let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.remove(0);
    st.drain_actions();
    change(&mut st);
    st.doc_version += 1;
    if subject_first {
        st.follow_subject();
        st.page_to_the_part();
    } else {
        st.page_to_the_part();
        st.follow_subject();
    }
    (st.target().clone(), st.selected_names(), places(&st.op_ui.params), st.has_page_edits(), st.status.to_string())
}

fn undo(st: &mut State, n: usize) {
    for _ in 0..n {
        st.history.undo(&st.world);
    }
}

#[test]
fn the_subject_and_the_places_come_in_any_order() {
    let turn = |st: &mut State| {
        st.history.execute(&st.world, AlignPartToSetup::turn_by(&st.world, "Setup1", [0.0, 0.0, 180.0], TurnPivot::WcsOrigin).unwrap());
    };
    // The operation is gone; another one has its name; its setup turns while the
    // other setup is the active one; and the same with another operation picked.
    let gone = |st: &mut State| undo(st, 2);
    let another = |st: &mut State| {
        let op = live(st, "Cut");
        undo(st, 2);
        st.history.execute(&st.world, CreateOperation::new(&st.world, "Cut", &op.tool, op.src, op.params).unwrap());
    };
    let elsewhere = |st: &mut State| {
        st.run(CommandKind::ActivateSetup(Some("Setup2".into())));
        turn(st);
    };
    let all: [Change; 4] = [("turn", &turn), ("gone", &gone), ("another", &another), ("elsewhere", &elsewhere)];
    for (what, change) in all {
        let (one, two) = (window(change, true), window(change, false));
        assert_eq!(one, two, "{what}");
        if what == "turn" || what == "elsewhere" {
            assert_eq!(one.2, [(-15.0, -3.0)], "{what}: the hole goes with the part");
        }
        if what == "another" {
            assert_eq!(one.0, UiTarget::None, "another operation with its name is another one");
        }
    }
}

/// An agent changes the document in the part of the frame that runs no command of
/// the window. The end of the frame takes both along.
#[test]
fn the_end_of_a_frame_takes_the_subject_and_the_places_along() {
    let mut st = drill([(-15.0, -3.0), (15.0, 3.0)]);
    open(&mut st, "Cut");
    let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.remove(0);
    st.drain_actions();
    super::turn_doors::agent(&mut st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] }));
    assert_eq!(places(&st.op_ui.params), [(-15.0, -3.0)]);
    // The operation is gone and another one with its name is there, in one frame.
    let op = live(&st, "Cut");
    undo(&mut st, 2);
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Cut", &op.tool, SrcRef::Entity("Plate".into()), op.params).unwrap());
    st.history.execute(&st.world, EditOperationLinks::new(&st.world, "Cut", None, Some(SrcRef::Stock)).unwrap());
    st.doc_version += 1;
    st.follow_the_document();
    assert_eq!(st.target(), &UiTarget::None);
}
