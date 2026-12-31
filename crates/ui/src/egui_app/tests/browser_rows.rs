//! #5498: the Browser row's state (word, mark, never truncated), the
//! Machine "not set" warning and the setup hint of revD; since #5952 on the
//! kit Browser's row, with "Show in Issues" on a refused row.
//! Gate map: covers ui::egui_app::browser_tree (row_state, machine row,
//! setup hint), tree_state and browser_kit (the kit row's state).
//! Provenance: our own tests; no HSMWorks material involved.

use std::collections::HashMap;

use solidcraft_ui_kit::Status;
use solidcraft_ui_kit::browser::BrowserState;

use super::pane_fold::{harness as blank, seeded};
use super::*;
use crate::egui_app::browser_kit::{self, Act, show_issues_label, status_of, word_on_row};
use crate::egui_app::browser_tree::{self, Leaf, row_state};
use crate::egui_app::tree_state::{RowState, Tone};
use crate::operation_state::{OperationState, Word};

const ALL: [Word; 7] = [Word::Blocked, Word::Never, Word::Stale, Word::PostRefused, Word::Review, Word::UpToDate, Word::Suppressed];

/// The Browser card's width at the two target screens: about 248 pt at
/// 1366 x 768 (revD) and 220 pt at 1024 x 640.
const CARD_WIDTHS: [f32; 2] = [248.0, 220.0];

fn long_name() -> String {
    "Finish the outer contour of the cam plate with the small tool ".chars().take(60).collect()
}

/// One operation row in the kit Browser, `width` points wide.
fn one_row(width: f32, label: String, state: RowState) -> Harness<'static, (BrowserState, Vec<Act>)> {
    let rows = vec![tree_rows::Row {
        label,
        suffix: String::new(), subtitle: String::new(),
        kind: tree_rows::Kind::Op,
        icon: None,
        state: Some(state), live: None, mark: None,
        selected: false,
        hidden: false,
        depth: 2,
    }];
    let leaves = vec![Leaf::Op("Op".into())];
    let mut h = Harness::builder().with_size(Vec2::new(width, 80.0)).build_ui_state(
        move |ui, (browser, acts): &mut (BrowserState, Vec<Act>)| {
            let (_, next) = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), None);
            acts.extend(next);
        },
        (BrowserState::default(), Vec::new()),
    );
    h.run_steps(2);
    h
}

/// (label right edge, state word rect) of a one-row tree, in screen points.
fn paint_one(width: f32, state: RowState) -> (f32, egui::Rect) {
    let h = one_row(width, long_name(), state.clone());
    let mut label_right = None;
    let mut word = None;
    for c in &h.output().shapes {
        let mut stack = vec![c.shape.clone()];
        while let Some(s) = stack.pop() {
            match s {
                egui::Shape::Vec(v) => stack.extend(v),
                egui::Shape::Text(t) if t.galley.text() == state.word => {
                    word = Some(egui::Rect::from_min_size(t.pos, t.galley.size()));
                }
                egui::Shape::Text(t) if t.galley.text().starts_with("Finish") => {
                    label_right = Some(t.pos.x + t.galley.size().x);
                }
                _ => {}
            }
        }
    }
    (label_right.expect("the name is drawn"), word.expect("the state word is drawn in full"))
}

#[test]
fn the_state_word_is_never_truncated_at_1366_and_1024() {
    for width in CARD_WIDTHS {
        // A refused row shows its mark and "Show in Issues", not the word
        // (`word_on_row`); the other words are drawn whole.
        for word in ALL.into_iter().filter(|w| !word_on_row(Some(&row_state(*w, ""))).is_empty()) {
            let (label_right, word_rect) = paint_one(width, row_state(word, "2D Contour"));
            assert!(word_rect.right() <= width, "{word:?} at {width}: the word ends inside the card");
            // The name took the cut: it ends before the word starts.
            assert!(label_right <= word_rect.left() + 0.5, "{word:?} at {width}: name {label_right} word {}", word_rect.left());
        }
    }
}

#[test]
fn each_state_has_a_word_and_a_mark_from_operation_state() {
    let table = [
        (Word::UpToDate, "Up to date", None),
        (Word::Never, "Never generated", None),
        (Word::Stale, "Needs regenerate", Some(Status::Warning)),
        (Word::Review, "Review", Some(Status::Warning)),
        (Word::PostRefused, "Refused", Some(Status::Error)),
        (Word::Blocked, "Refused", Some(Status::Error)),
        (Word::Suppressed, "Suppressed", None),
    ];
    for (word, text, mark) in table {
        assert_eq!(word.text(), text);
        let st = row_state(word, "2D Contour");
        assert_eq!((st.word, status_of(st.tone)), (text, mark));
    }
    // The seed's row reads the same word as OperationState says.
    let h = seeded();
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("seed op");
    let os = OperationState::of(w, &e);
    let (rows, _) = panes::browser_rows(&h.state().state);
    let st = rows.iter().find(|r| r.label == "Contour1").and_then(|r| r.state.clone()).expect("state column");
    assert_eq!(st.word, os.headline());
    assert_eq!(st.word, "Refused", "the seed's shank hits stop the post");
    // The accessible name carries the word.
    assert_eq!(h.get_by_label("Browser: Contour1").value().as_deref(), Some("Refused"));
}

#[test]
fn a_missing_machine_marks_its_setup_with_a_warning() {
    assert!(browser_tree::machine_missing(&(String::new(), None)));
    assert!(!browser_tree::machine_missing(&("mill.mch".to_owned(), None)));
    let h = blank();
    let (rows, _) = panes::browser_rows(&h.state().state);
    let row = rows.iter().find(|r| r.label == "Setup").expect("the setup's row");
    let st = row.state.as_ref().expect("the warning");
    assert_eq!((st.word, st.tone), ("no machine", Tone::Warn));
    assert_eq!(status_of(st.tone), Some(Status::Warning), "the row wears the warning mark");
    assert!(row.subtitle.starts_with("no machine \u{b7} "), "{}", row.subtitle);
    assert_eq!(h.get_by_label("Browser: Setup").value().as_deref(), Some("no machine"));
    // #6300: the hover is short; the reason is a row of the Issues card.
    assert_eq!(st.hover, "No machine - see Issues");
    let issues = crate::egui_app::issues_card::rows::collect(&h.state().state);
    assert!(
        issues.iter().any(|r| r.cause.starts_with("No machine: travel and fixture checks did not run")),
        "{issues:?}"
    );
}

/// Flow slice 8: the first steps are the checklist of the Setup home, not a
/// guide under the tree.
#[test]
fn the_browser_has_no_guide_under_the_tree() {
    let h = blank();
    assert!(h.query_by_label_contains("Set up first").is_none());
}

/// #5952, the interim of the kit's missing state slot: a refused row wears
/// the error mark and offers "Show <name> in Issues" (#5887); a stale row
/// offers nothing.
#[test]
fn a_refused_row_offers_show_in_issues() {
    let mut h = one_row(248.0, "Op".into(), row_state(Word::Failed, "2D Contour"));
    h.get_by_label(&show_issues_label("Op")).click();
    h.run_steps(2);
    assert_eq!(h.state().1, vec![Act::ShowIssues(0)]);
    assert_eq!(h.get_by_label("Browser: Op").value().as_deref(), Some("Failed"), "the word stays the row's value");
    let stale = one_row(248.0, "Op".into(), row_state(Word::Stale, "2D Contour"));
    assert!(stale.query_by_label(&show_issues_label("Op")).is_none(), "a stale row is no refusal");
}

/// The texts painted by a one-row tree of `state` with the glyphs loaded.
fn texts_with_glyphs(width: f32, name: &str, word: Word) -> (Vec<String>, Option<String>) {
    let rows = vec![tree_rows::Row {
        label: name.to_owned(),
        suffix: String::new(), subtitle: String::new(),
        kind: tree_rows::Kind::Op,
        icon: None,
        state: Some(row_state(word, "2D Contour")), live: None, mark: None,
        selected: false,
        hidden: false,
        depth: 2,
    }];
    let leaves = vec![Leaf::Op("Op".into())];
    let mut icons = None;
    let mut h = Harness::builder().with_size(Vec2::new(width, 80.0)).build_ui_state(
        move |ui, browser: &mut BrowserState| {
            let set = icons.get_or_insert_with(|| crate::egui_app::icons::IconSet::load(ui.ctx()));
            let _ = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), Some(set));
        },
        BrowserState::default(),
    );
    h.run_steps(4);
    let mut out = Vec::new();
    for c in &h.output().shapes {
        let mut stack = vec![c.shape.clone()];
        while let Some(s) = stack.pop() {
            match s {
                egui::Shape::Vec(v) => stack.extend(v),
                egui::Shape::Text(t) => out.push(t.galley.rows.iter().map(|r| r.text()).collect::<String>()),
                _ => {}
            }
        }
    }
    (out, h.get_by_label(&format!("Browser: {name}")).value())
}

/// Flow design 2.3: a quiet state is its glyph; a state that needs the user
/// adds its word where it fits whole, and never a cut word. The word is the
/// accessible value in each case.
#[test]
fn a_row_shows_a_whole_word_or_its_glyph_never_a_cut_word() {
    for (word, wide_shows) in [(Word::UpToDate, false), (Word::Never, false), (Word::Stale, true), (Word::Suppressed, true)] {
        for (width, name) in [(420.0, "Op"), (220.0, "Rough outside")] {
            let (texts, value) = texts_with_glyphs(width, name, word);
            assert_eq!(value.as_deref(), Some(word.text()));
            let whole = texts.iter().any(|t| t == word.text());
            assert_eq!(whole, wide_shows && width > 400.0, "{word:?} at {width}: {texts:?}");
            assert!(texts.iter().any(|t| t == name), "the name is whole: {texts:?}");
            assert!(whole || !texts.iter().any(|t| t.contains('\u{2026}')), "no cut word: {texts:?}");
        }
    }
}
