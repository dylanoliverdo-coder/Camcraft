//! Page group 4 (24 Dec), the states of one operation: the flute note, the
//! notes only, a clean operation, and the findings about
//! the line after a generation and the review notes. Split from
//! `operation_state.rs`, which stays under its size.
//! Gate map: covers ui::operation_state, ui::egui_app::issues_card (rows).
//! Provenance: our own tests; no HSMWorks material involved.

use super::*;

/// Owner, 21 Dec (D33): a cut deeper than the flutes is a normal way to work.
/// The note alone gives no word, no colour, no count and no Issues row.
#[test]
fn a_flute_note_alone_asks_for_nothing() {
    use camcraft_app::schema::Toolpath;
    use camcraft_app::verify::Warning;
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), vec![Warning::FluteShort { at: 0, flute_mm: 20.0, depth_mm: 34.0 }]));
        assert!(!camcraft_app::operation::post_hold(w, &e).holds(), "and the post never held it");
    }
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!((os.word, os.warnings, os.refusing), (Word::UpToDate, 0, 0), "{os:?}");
    let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
    assert!(!rows.iter().any(|r| r.op.as_deref() == Some("Contour1")), "{rows:?}");
}

#[test]
fn a_clean_operation_still_reads_up_to_date() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let os = contour_state(&h);
    assert_eq!((os.word, os.warnings), (Word::UpToDate, 0), "{os:?}");
    let (line, tone, _) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Up to date"), "{line}");
    assert_eq!(tone, Tone::Ok);
    assert!(browser_row_suffix(&h).contains("Up to date") && !browser_row_suffix(&h).contains("Refused"));
    fold_both(&mut h);
    let props = chip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t == "\u{2714} Up to date"), "{props:?}");
    let browser = chip_texts(&h, &Tab::Browser);
    assert!(browser.iter().any(|t| t == "\u{2714} Up to date"), "{browser:?}");
}


/// Beside a finding that stops the post, the flute note stays in the count of
/// the operation (the post's own count); only alone is it quiet. Pins the
/// `hold.blocking == 0` limit of `OperationState`.
#[test]
fn a_flute_note_beside_a_blocking_finding_still_counts() {
    use camcraft_app::schema::Toolpath;
    use camcraft_app::verify::Warning;
    let mut h = seeded();
    let before = contour_state(&h);
    assert!(before.refusing > 0, "the seed's shank hits stop the post: {before:?}");
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        let mut warnings = tp.warnings.clone();
        warnings.push(Warning::FluteShort { at: 0, flute_mm: 20.0, depth_mm: 34.0 });
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), warnings));
    }
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!(os.warnings, before.warnings + 1, "the flute note counts beside a blocking finding: {os:?}");
}

/// The review notes that hold the post are in the Issues row of the
/// operation (main reads them through `turn_places::review_notes`, which also
/// has the note of a turned pattern folder). Pins both readers of the row.
#[test]
fn a_review_note_that_holds_the_post_stands_in_its_issues_row() {
    use crate::egui_app::issues_card::rows::collect;
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let mut meta = model::operation_meta_of(w, &e);
        meta.needs_review = vec!["Legacy rest settings were dropped".into()];
        e.entity_view(w).set(meta);
    }
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!((os.word, os.refusing), (Word::PostRefused, 0), "the note alone holds the post: {os:?}");
    let rows = collect(&h.state().state);
    let row = rows.iter().find(|r| r.op.as_deref() == Some("Contour1")).expect("its row");
    assert!(row.cause.contains("Legacy rest settings were dropped"), "{}", row.cause);
}

/// The line after a generation says "ready, no
/// warnings" only for the state word Up to date. Any other word says itself
/// and why, and the facts that main told (levels, plunge feed) stay.
#[test]
fn the_line_after_a_generation_says_the_state_word_and_keeps_main_facts() {
    use camcraft_app::schema::Toolpath;
    use camcraft_app::verify::Warning;
    let facts = "105 moves (7 plunge(s) @ 300 mm/min, 7 level(s), 35 arc(s))";
    let mut h = seeded();
    generate_shallow(&mut h);
    let os = contour_state(&h);
    assert_eq!(os.word, Word::UpToDate, "{os:?}");
    assert_eq!(os.generated_text("Contour1", Some("est 0:29"), facts), format!("Contour1 is ready: 0:29, {facts}, no warnings"));
    // An advisory warning: Review, said with its count.
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), vec![Warning::Scallop { at: 0, mm: 0.02, gate_mm: 0.01 }]));
    }
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!(os.word, Word::Review, "{os:?}");
    let text = os.generated_text("Contour1", None, facts);
    assert!(text.starts_with("Contour1: Review - 1 warning - see Issues") && text.contains(facts) && !text.contains("no warnings"), "{text}");
    // A review note that holds the post, with no warning at all.
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), Vec::new()));
        let mut meta = model::operation_meta_of(w, &e);
        meta.needs_review = vec!["Legacy rest settings were dropped".into()];
        e.entity_view(w).set(meta);
    }
    h.run_steps(2);
    let os = contour_state(&h);
    assert_eq!(os.word, Word::PostRefused, "{os:?}");
    let text = os.generated_text("Contour1", None, facts);
    assert!(text.contains("is refused: it needs review before posting") && !text.contains("no warnings") && text.contains(facts), "{text}");
}
