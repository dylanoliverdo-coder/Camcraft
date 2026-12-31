//! #342: a setup has ONE work coordinate system, by the word that its post
//! writes, never G54..G59 slot rows. The Browser says it in the tooltip of the
//! setup; the Work zero group of its page edits that one origin through the
//! undoable `SetWcs`.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;

fn wcs_words(state: &State) -> Vec<String> {
    let (rows, _) = panes::browser_rows(state);
    rows.iter().flat_map(|r| r.suffix.lines()).filter_map(|l| l.strip_prefix("Work zero: ").map(str::to_owned)).collect()
}

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

#[test]
fn the_browser_shows_one_wcs_per_setup_and_no_slot_rows() {
    let mut state = State::new();
    assert_eq!(wcs_words(&state), ["G54"], "a document without setups");
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(1) });
    // #343: every setup node shows its own one WCS.
    let both = ["G54", "G55"];
    assert_eq!(wcs_words(&state), both, "Setup1's and Setup2's one WCS each");
    let (rows, _) = panes::browser_rows(&state);
    for slot in ["G54", "G55", "G56", "G57", "G58", "G59"] {
        assert!(!rows.iter().any(|r| r.label == slot), "no {slot} slot row");
    }
    assert!(rows.iter().filter(|r| r.suffix == "not placed").all(|r| r.label == "Work zero"), "no unplaced slot rows");
    run(&mut state, CommandKind::ActivateSetup(Some("Setup1".into())));
    assert_eq!(wcs_words(&state), both, "activation moves no row");
}

#[test]
fn the_wcs_row_edits_the_active_setups_origin_undoably() {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::SetWcs { pos: [7.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    assert_eq!(state.status, "WCS (G54) origin set");
    let x = |s: &State, setup: &str| {
        camcraft_app::setup::wcs_entity(&s.world, Some(setup))
            .and_then(|e| model::transform_of(&s.world, &e))
            .map(|l| l.pos.x)
    };
    assert_eq!(x(&state, "Setup2"), Some(7.0));
    assert_eq!(x(&state, "Setup1"), None, "the other setup's WCS is untouched");
    // Relabelling it moves nothing.
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(3) });
    assert_eq!(x(&state, "Setup2"), Some(7.0));
    assert!(UiTarget::Wcs.resolves_in(&state.world));
    run(&mut state, CommandKind::Undo);
    run(&mut state, CommandKind::Undo);
    assert_eq!(x(&state, "Setup2"), None, "undo removes the placement");
    run(&mut state, CommandKind::Redo);
    assert_eq!(x(&state, "Setup2"), Some(7.0), "redo puts it back");
}

/// #876: the WCS page shows its work-offset dropdown (drawn under the page
/// text, #343) and no label on that page points at "the Setups page" - the
/// stale hint that sent the user looking for a control that was right there.
#[test]
fn the_wcs_page_shows_the_work_offset_dropdown_and_no_setups_page_pointer() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        // #870: the page's origin line made it one row taller; 900 px
        // keeps its foot in view without scrolling. #655: SolidCraft's IBM
        // Plex lines are taller: 1000 px.
        .with_size(Vec2::new(1280.0, 1000.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.drain_actions();
        crate::actions::target(st, UiTarget::Wcs);
    }
    h.run_steps(3);
    for _ in 0..6 {
        if super::structural::painted(&h)
            .iter()
            // #655: the line the assert below reads (the old G54-G59
            // wording never matched, so the loop always scrolled).
            .any(|(t, _)| t.starts_with("Work offset:") && t.ends_with("It does not move the origin."))
        {
            break;
        }
        let pane = super::anchors::pane_center(&h, &Tab::Properties);
        wheel(&mut h, pane, -220.0);
    }
    let texts = super::structural::painted(&h);
    assert!(
        texts.iter().any(|(t, _)| t == "Work offset: the offset this setup posts, as its post names it. It does not move the origin."),
        "the WCS page names the work offset in plain words: {texts:?}"
    );
    assert!(
        !texts.iter().any(|(t, _)| t.contains("Setups page")),
        "no WCS-page label points at the Setups page: {texts:?}"
    );
    // The dropdown itself: an unset setup reads offset 1 in the combo,
    // named by its post (#931).
    h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("Work offset 1 (G54)"));
    // Flow slice 7: the offset comes first, then the point and the numbers.
    let top = |t: &str| h.get_by_label(t).rect().top();
    assert!(top("Work offset") < top("Anchor on") && top("Anchor on") < top("Origin and orientation"));
}

/// #1648: there is one work offset control, in the Work zero group.
#[test]
fn the_work_offset_control_is_once_in_the_work_zero_group() {
    let _g = snapshot_guard();
    let combos = |h: &Harness<'_, ShellUi>| {
        h.query_all_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("Work offset 1 (G54)")).count()
    };
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.drain_actions();
        crate::actions::target(st, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Fixtures));
    }
    h.run_steps(3);
    assert_eq!(combos(&h), 0, "a folded Work zero group draws no combo");
    crate::actions::target(&mut h.state_mut().state, UiTarget::Wcs);
    h.run_steps(3);
    assert_eq!(combos(&h), 1, "the WCS page has the work offset combo");
    // The row label carries no Setup-page indent inside its own group.
    assert_eq!(h.query_all_by_label("Work offset").count(), 1, "one plain row label");
    assert!(h.query_all_by_label("    Work offset").next().is_none(), "no indented row label");
}

/// #6132: on a Heidenhain post (whose work offsets are presets) the picker uses
/// the post's word ("preset"), not "G54", also without a declared setup.
#[test]
fn the_work_offset_picker_uses_the_posts_word_without_a_setup() {
    let _g = snapshot_guard();
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1000.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::SelectPostNamed("Heidenhain Klartext".into()));
        st.drain_actions();
        crate::actions::target(st, UiTarget::Wcs);
    }
    h.run_steps(3);
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox
            && n.value().as_deref() == Some("Work offset 1 (preset 1)")
    });
}

/// #6132: NewDocument resets the document-level work offset singleton so a
/// fresh blank never inherits a preset from the previous document.
#[test]
fn new_document_resets_document_work_offset() {
    let mut state = State::new();
    run(&mut state, CommandKind::SelectPostNamed("Heidenhain Klartext".into()));
    run(&mut state, CommandKind::SetDocumentWorkOffset { slot: Some(4) });
    assert_eq!(camcraft_app::setup::document_work_offset(&state.world), Some(4));
    assert_eq!(camcraft_app::setup_offsets::index(&state.world, None), 5);

    state.discard_confirmed = true;
    run(&mut state, CommandKind::NewDocument);
    assert_eq!(camcraft_app::setup::document_work_offset(&state.world), None);
    assert_eq!(camcraft_app::setup_offsets::index(&state.world, None), 1);
    assert_eq!(camcraft_app::setup::wcs_name(&state.world, None), "G54");
}
