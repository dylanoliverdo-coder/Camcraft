//! A text that gives the same tool (a helix of 30 typed as 30.0, a space after
//! a note) is no edit: each way out goes on, nothing is written, and the form
//! is read again. A refused edit beside it still keeps the editor open.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own tests over our own command history; no HSMWorks
//! material involved.

use super::super::tool_library_assembly::window;
use super::super::tool_library_editor::{H, click_window_button, draft, tool, two_tools};
use super::{TOOL, close_window, open_tool};
use crate::egui_app::tool_library_dialog::frame::{APPLY, BACK};
use crate::state::ErrorScope;

/// The tool states a helix of 30 and a note.
fn with_helix() -> H {
    let mut h = window();
    two_tools(&mut h);
    h.state_mut().state.open_tool_in_library(TOOL);
    h.run_steps(3);
    draft(&mut h).helix_deg = "30".into();
    draft(&mut h).notes = "sharp".into();
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    assert_eq!(tool(&h, TOOL).catalog.helix_deg, Some(30.0));
    h
}

type Text = (&'static str, fn(&mut crate::state::ToolUi));
const TEXTS: [Text; 3] = [
    ("helix 30.0", |d| d.helix_deg = "30.0".into()),
    ("helix with a space", |d| d.helix_deg = " 30".into()),
    ("note with a space", |d| d.notes = "sharp ".into()),
];

type Way = (&'static str, fn(&mut H));
const WAYS: [Way; 4] = [
    ("List", |h| click_window_button(h, BACK)),
    ("the cross", close_window),
    ("another tool", |h| {
        let other = h.state().state.tool_names().into_iter().find(|n| n != TOOL).expect("a second tool");
        crate::egui_app::tool_summary::open_numbers(&mut h.state_mut().state, &other, None);
        h.run_steps(3);
    }),
    ("Apply", |h| click_window_button(h, APPLY)),
];

#[test]
fn a_text_that_gives_the_same_tool_stops_no_way_out() {
    let mut lines = Vec::new();
    for (text, set) in &TEXTS {
        for (name, way) in &WAYS {
            let mut h = with_helix();
            set(draft(&mut h));
            h.run_steps(2);
            let (done, stored) = (h.state().state.history.done_len(), tool(&h, TOOL));
            way(&mut h);
            let st = &h.state().state;
            let out = if *name == "Apply" { st.unapplied_drafts().is_empty() } else { open_tool(&h).as_deref() != Some(TOOL) };
            let same = st.history.done_len() == done && tool(&h, TOOL) == stored;
            lines.push(format!("{text} | {name} | {} | {} | {}", if out { "out" } else { "STAYS" }, if same { "nothing written" } else { "WRITTEN" }, *st.status));
        }
    }
    let table = lines.join("\n");
    println!("{table}");
    assert!(!table.contains("STAYS") && !table.contains("WRITTEN") && !table.contains("speed"), "\n{table}");
}

/// After Apply the form shows the number as the tool has it.
#[test]
fn an_apply_of_the_same_tool_reads_the_form_again() {
    let mut h = with_helix();
    draft(&mut h).helix_deg = "30.0".into();
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    assert_eq!((draft(&mut h).helix_deg.clone(), open_tool(&h)), ("30".to_owned(), Some(TOOL.to_owned())));
}

/// The same text beside a number that is refused: the editor stays on each
/// click, with the reason and with every typed value.
#[test]
fn a_refused_edit_beside_the_same_text_keeps_the_editor() {
    for (name, way) in &WAYS {
        let mut h = with_helix();
        draft(&mut h).helix_deg = "30.0".into();
        draft(&mut h).diameter = 0.0;
        h.run_steps(2);
        for _ in 0..2 {
            way(&mut h);
            assert_eq!(open_tool(&h).as_deref(), Some(TOOL), "{name}");
            let typed = draft(&mut h).clone();
            assert_eq!((typed.helix_deg.as_str(), typed.diameter), ("30.0", 0.0), "{name}: the typed values");
            assert!(h.state().state.error_for(ErrorScope::Tool).is_some_and(|w| w.contains("diameter 0")), "{name}: {}", *h.state().state.status);
        }
    }
}
