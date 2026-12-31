//! The thing of a page comes back with the undo of its own delete, and nothing else opens
//! in its place; and the row of a folded setup has the words that the user saw.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, DeleteEntity};
use camcraft_app::model;

use super::super::*;
use super::rows::{st, there, window};
use super::things::agent;
use crate::egui_app::panes::{Cmd, run_cmd};

/// The first edit of a project that was just opened is a delete: its undo opens the page
/// again and picks the operation, as after any other edit.
#[test]
fn the_undo_of_a_first_delete_opens_the_page_again() {
    for first in [true, false] {
        let mut h = window();
        if first {
            st(&mut h).history.clear();
            h.run_steps(3);
        }
        assert_eq!((h.state().state.history.can_undo(), h.state().state.open_operation()), (!first, Some("Contour1")), "the input state");
        for _ in 0..2 {
            h.key_press(egui::Key::Delete);
            h.run_steps(4);
            assert!(!there(&h, "Contour1"), "the input state");
            run_cmd(Cmd::Undo, st(&mut h));
            h.run_steps(4);
            let s = &h.state().state;
            assert_eq!((s.open_operation(), s.selected_names()), (Some("Contour1"), vec!["Contour1".to_owned()]), "first {first}");
        }
    }
}

/// An agent takes the operation away and does one more step before the window looks. The
/// undo of that other step brings nothing back: another operation with the name is not
/// the thing of the page. The undo of both steps brings the operation itself back.
#[test]
fn an_agent_that_replaces_a_thing_does_not_open_it() {
    for (first, both) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut h = window();
        if first {
            st(&mut h).history.clear();
            h.run_steps(3);
        }
        let w = &h.state().state.world;
        let op = model::operation_of(w, &model::find_by_name(w, "Contour1").expect("there")).expect("an operation");
        let tool = model::tool_of(w, &model::find_by_name(w, &op.tool).expect("its tool")).expect("a tool");
        assert_eq!(h.state().state.open_operation(), Some("Contour1"), "the input state");
        agent(&mut h, |s| {
            s.history.execute(&s.world, DeleteEntity::new(&s.world, "Contour1").expect("a delete"));
            s.history.execute(&s.world, AddTool::new(&s.world, "Q", tool).expect("a tool"));
        });
        run_cmd(Cmd::Undo, st(&mut h));
        h.run_steps(4);
        assert!(!there(&h, "Q") && !there(&h, "Contour1"), "the input state");
        if both {
            run_cmd(Cmd::Undo, st(&mut h));
            h.run_steps(4);
            assert_eq!(h.state().state.open_operation(), Some("Contour1"), "first {first}: the thing itself");
            continue;
        }
        agent(&mut h, |s| s.history.execute(&s.world, CreateOperation::new(&s.world, "Contour1", &op.tool, op.src.clone(), op.params.clone()).expect("an operation")));
        let s = &h.state().state;
        assert_eq!((s.open_operation(), s.selected_names()), (None, Vec::new()), "first {first}");
        run_cmd(Cmd::Delete, st(&mut h));
        h.run_steps(4);
        assert!(there(&h, "Contour1"), "first {first}: {}", *h.state().state.status);
    }
}

/// The folded row has the words of the row that the user saw, also after a rename of the
/// folder of a pattern, whose key is another word.
#[test]
fn a_folded_setup_has_the_words_of_the_row() {
    use crate::egui_app::browser_tree::Leaf;
    let mut h = window();
    let s = st(&mut h);
    let kind = camcraft_app::schema::PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
    let folder = camcraft_app::commands::CreatePatternFolder::new(&s.world, &kind, Default::default(), &["Contour1".to_owned()]).expect("a folder");
    s.history.execute(&s.world, folder);
    let name = model::named_entities(&s.world).into_iter().find(|(_, e)| camcraft_app::pattern_folder::is_pattern(&s.world, e)).map(|(n, _)| n).expect("the folder");
    for (key, label) in [(name.as_str(), "Six pockets"), ("Contour1", "Outside")] {
        let rename = camcraft_app::commands::RenameOperation::new(&s.world, key, label).expect("a rename");
        s.history.execute(&s.world, rename);
    }
    s.doc_version += 1;
    h.run_steps(4);
    for (key, words) in [(name.as_str(), "Six pockets"), ("Contour1", "Outside")] {
        st(&mut h).set_setup_open("Setup1", true);
        let (rows, leaves) = panes::browser_rows(&h.state().state);
        let at = leaves.iter().position(|l| matches!(l, Leaf::Op(n) if n == key)).expect("its row");
        assert_eq!(rows[at].label, words, "the input state");
        crate::egui_app::browser_pane::click(st(&mut h), Leaf::Op(key.to_owned()));
        h.run_steps(4);
        st(&mut h).set_setup_open("Setup1", false);
        let (rows, leaves) = panes::browser_rows(&h.state().state);
        let at = leaves.iter().position(|l| matches!(l, Leaf::Setup(n) if n == "Setup1")).expect("its row");
        assert_eq!(rows[at].subtitle, format!("{words} is marked"));
    }
}
