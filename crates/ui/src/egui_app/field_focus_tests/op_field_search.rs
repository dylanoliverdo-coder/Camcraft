//! #6443: the command search lists a few fields of the OPEN operation
//! (Stepdown, Break-through); a pick opens the section, focuses the field
//! and leaves its value as it was.
//! Provenance: our own tests over our own egui pages; no HSMWorks material.

use egui_kittest::kittest::Queryable;

use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{KindInfo, OpType};

use crate::egui_app::dialog_tests::{opened, page, pocket};
use crate::egui_app::op_tabs::{SEC_HEIGHTS, SEC_PASSES};
use crate::egui_app::panes::search_hits;
use crate::egui_app::test_harness::Harness;
use crate::state::State;

type H = Harness<'static, State>;

fn retype(state: &mut State, ty: OpType) {
    let k = KindInfo::ALL.iter().position(|k| k.ty == ty).expect("the kind");
    state.op_ui.params = crate::operations::retype(&state.op_ui.params, k);
}

fn open(ty: OpType, tab: usize) -> H {
    let mut state = opened(pocket(Entry3D::Plunge));
    retype(&mut state, ty);
    state.op_tab = tab;
    let mut h = page(state);
    h.run();
    h
}

#[test]
fn the_search_lists_the_fields_of_the_open_operation_only() {
    let h = open(OpType::Pocket, SEC_PASSES);
    let found = search_hits(h.state(), "stepdown");
    let f = found.first().and_then(|x| x.field).expect("Stepdown is listed first");
    assert_eq!((f.label, f.section), ("Stepdown", SEC_HEIGHTS));
    assert_eq!(found[0].path, "Operation › Heights");
    assert!(search_hits(h.state(), "break-through").iter().all(|x| x.field.is_none()), "a pocket has no break-through");
    let none = State::new();
    assert!(search_hits(&none, "stepdown").iter().all(|x| x.field.is_none()), "no open operation, no field rows");
}

#[test]
fn switching_the_operation_replaces_the_rows() {
    let mut h = open(OpType::Pocket, SEC_PASSES);
    assert!(search_hits(h.state(), "stepdown").iter().any(|x| x.field.is_some()));
    retype(h.state_mut(), OpType::Drill);
    let drill = search_hits(h.state(), "break");
    assert!(drill.iter().any(|x| x.field.map(|f| f.label) == Some("Break-through")), "{drill:?}");
    assert!(search_hits(h.state(), "stepdown").iter().all(|x| x.field.is_none()), "the pocket's row is gone");
}


#[test]
fn every_table_row_is_drawn_on_its_section_for_its_kinds() {
    for f in crate::egui_app::panes::OP_FIELDS {
        for &kind in f.kinds {
            let h = open(kind, f.section);
            // A Face draws Stepdown only when staged; its choice is the
            // visible door then.
            let want = if kind == OpType::Face { "Stage down to Cut Z" } else { f.label };
            assert!(h.query_all_by_label_contains(want).next().is_some(), "{kind:?}: the page draws {want} on section {}", f.section);
        }
    }
}

#[test]
fn the_search_lists_each_table_row_for_each_of_its_kinds() {
    for f in crate::egui_app::panes::OP_FIELDS {
        for &kind in f.kinds {
            let h = open(kind, SEC_PASSES);
            let found = search_hits(h.state(), f.name);
            assert!(found.iter().any(|x| x.field.map(|r| r.label) == Some(f.label)), "{kind:?}: {} is listed", f.label);
        }
    }
}
