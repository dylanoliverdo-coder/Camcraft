//! #6120: UI tests for the Tool Library's visible "New indexable mill…" path.
//! Verifies that the button is reachable in the Tool Library header, opens the
//! modal seeded with starter bodies and inserts, creates a normal tool in the
//! document without editing files, and refuses incomplete or incompatible seats
//! by name.

use camcraft_app::model;
use egui_kittest::kittest::Queryable;

use super::tool_library_components::{lib_dir, shell};
use super::tool_library_editor::{click_window_button, library_window};
use crate::egui_app::tool_library_dialog::indexable_mill;

#[test]
fn new_indexable_mill_button_creates_tool_in_document() {
    let dir = lib_dir("indexable-create");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.run_steps(2);

    // The "New indexable mill…" button is visible in the Tool Library window.
    click_window_button(&mut h, indexable_mill::OPEN);
    h.run_steps(2);

    // Draft is open and seeded with a built-in body and compatible insert.
    {
        let draft = h
            .state()
            .state
            .tool_library
            .as_ref()
            .and_then(|v| v.indexable_mill.as_ref())
            .expect("indexable mill modal is open");
        assert!(!draft.body_id.is_empty());
        assert!(draft.group_insert_id.is_some());
    }

    // Set a custom name and 4 seats, then click "Create indexable mill".
    {
        let draft = h
            .state_mut()
            .state
            .tool_library
            .as_mut()
            .and_then(|v| v.indexable_mill.as_mut())
            .expect("draft");
        draft.name = "MyIndexable25".into();
        draft.seat_count = 4;
    }
    h.run_steps(2);

    let create_btn = h.get_by_label(indexable_mill::CREATE);
    create_btn.click();
    h.run_steps(2);

    // The new tool appears in the document with 4 effective teeth and indexable facts.
    let world = &h.state().state.world;
    let entity =
        model::find_by_name(world, "MyIndexable25").expect("MyIndexable25 created in document");
    let tool = model::tool_of(world, &entity).expect("tool def");
    assert_eq!(tool.flutes, Some(4));
    assert!(tool.indexable.is_some(), "indexable facts recorded on tool");
    assert!(
        camcraft_app::tool_assembly::assembly_of(world, &entity).is_some(),
        "physical assembly recorded"
    );
    assert!(
        h.state()
            .state
            .tool_library
            .as_ref()
            .and_then(|v| v.indexable_mill.as_ref())
            .is_none(),
        "modal closes after creation"
    );
    let _ = library_window(&h);
}

#[test]
fn new_indexable_mill_refuses_incomplete_and_incompatible_seats() {
    let dir = lib_dir("indexable-refuse");
    let mut h = shell(&dir);
    h.state_mut().state.open_tool_library();
    h.state_mut().state.open_indexable_mill();
    h.step();

    // Unassigned insert (incomplete seat) shows refusal and commit fails by name.
    {
        let draft = h
            .state_mut()
            .state
            .tool_library
            .as_mut()
            .and_then(|v| v.indexable_mill.as_mut())
            .expect("draft");
        draft.group_insert_id = None;
    }
    h.step();
    let err = h
        .state_mut()
        .state
        .commit_indexable_mill()
        .expect_err("refuse unassigned seat");
    assert!(err.contains("incomplete"), "{err}");

    // Incompatible insert (SEHT 1204 on APMT 1135 body) is refused by name.
    {
        let draft = h
            .state_mut()
            .state
            .tool_library
            .as_mut()
            .and_then(|v| v.indexable_mill.as_mut())
            .expect("draft");
        draft.group_insert_id = Some("builtin:insert:SEHT120408".into());
    }
    h.step();
    let err = h
        .state_mut()
        .state
        .commit_indexable_mill()
        .expect_err("refuse incompatible insert");
    assert!(err.contains("does not fit"), "{err}");
}
