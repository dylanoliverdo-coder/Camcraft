//! "Suppressed" is a state of an operation (flow slice 1): each surface says
//! that one word, and nothing of a path that is not in the program.
//! Gate map: covers ui::operation_state, ui::egui_app::tree_state,
//! ui::egui_app::workspace (fold_state) and ui::egui_app::issues_card (rows).
//! Provenance: our own tests; no HSMWorks material involved.

use super::operation_state::{browser_row_suffix, contour_state, fold_both, refuse_contour};
use super::pane_fold::{chip_texts, seeded};
use super::*;
use crate::egui_app::layout::Tone;
use crate::egui_app::op_page;
use crate::operation_state::Word;

/// "Suppressed" is a state (#110): the row, the band and the Post window
/// say that word and nothing of the path, the folded Browser does not count
/// the operation, and the Issues card holds no failure for it. Undo brings
/// the refusal back.
#[test]
fn a_suppressed_operation_says_suppressed_on_every_surface() {
    use crate::egui_app::issues_card::rows::collect;
    let mut h = seeded();
    h.state_mut().state.pending.push_back(CommandKind::SuppressOperation { name: "Contour1".into(), suppressed: true });
    h.run_steps(3);
    let os = contour_state(&h);
    // The post does not judge a suppressed path, so nothing refuses it.
    assert_eq!((os.word, os.path), (Word::Suppressed, Word::Review), "{os:?}");
    let (line, tone, _) = op_page::status_text(&h.state().state, "Contour1");
    assert_eq!((line.as_str(), tone), ("Suppressed", Tone::Quiet));
    let (rows, _) = panes::browser_rows(&h.state().state);
    let st = rows.iter().find(|r| r.label == "Contour1").and_then(|r| r.state.clone()).expect("the row's state");
    assert_eq!((st.word, st.tone), ("Suppressed", crate::egui_app::tree_state::Tone::Out));
    let row = browser_row_suffix(&h);
    assert_eq!(row.matches("uppressed").count() + row.matches("SUPPRESSED").count(), 1, "one word, one time: {row}");
    let rows = collect(&h.state().state);
    // The one operation is out, so there is no program: one row says why the
    // post is off, and the folded Browser is not "all well".
    assert!(camcraft_app::posting::post_setup_unwritten(&h.state().state.world).is_err(), "the post refuses the document");
    let stops: Vec<_> = rows.iter().filter(|r| r.say.stops).map(|r| r.title().to_owned()).collect();
    assert_eq!(stops, ["Every operation is suppressed: there is no program to post."], "{rows:?}");
    fold_both(&mut h);
    let texts = chip_texts(&h, &Tab::Browser);
    assert!(texts.iter().any(|t| t.ends_with("Suppressed \u{b7} no program") && !t.contains('\u{2714}')), "{texts:?}");
    let texts = chip_texts(&h, &Tab::Properties);
    assert!(texts.iter().any(|t| t == "\u{2714} Suppressed"), "{texts:?}");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(contour_state(&h).word, Word::PostRefused);
}

/// A refused run of a suppressed operation is told in the Issues card as a
/// note: it holds no post, and it is not lost.
#[test]
fn a_failed_run_of_a_suppressed_operation_is_a_note() {
    use crate::egui_app::issues_card::rows::{Level, collect};
    let mut h = seeded();
    refuse_contour(&mut h);
    let suppress = camcraft_app::commands::EditOperationParams::with_suppressed(&h.state().state.world, "Contour1", true).expect("suppress");
    let st = &mut h.state_mut().state;
    st.history.execute(&st.world, suppress);
    st.doc_version += 1;
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!((os.word, os.path), (Word::Suppressed, Word::Failed), "{os:?}");
    // The document has a row of its own beside it: nothing is left to post.
    let rows: Vec<_> = collect(&h.state().state).into_iter().filter(|r| r.op.as_deref() == Some("Contour1")).collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].level, Level::Note);
    assert!(rows[0].cause.contains("the test refuses it"), "{rows:?}");
}
