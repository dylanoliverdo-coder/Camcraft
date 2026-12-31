//! What the page says is what the page shows: the
//! suggestion, the recipe, the Auto side, the row that a refusal names, and an
//! inch number typed back.
//! Gate map: covers ui::egui_app (feeds_page, params_page, fields_origin,
//! issues_card::refusal_field, browser_pane::cut_recipe_dialog).
//! Provenance: our own tests; no vendor material.

use camcraft_app::cut_recipe;
use camcraft_app::machining2d::Side;
use camcraft_app::operation::{Height, KindInfo, OpType};

use super::*;
use crate::egui_app::issues_card::refusal_field;
use crate::egui_app::layout::{field_find, field_mark};
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_GEO};
use crate::egui_app::tests::operation_context_menu::{click_save_dialog_button, enter_recipe_name, from_context_menu, recipe_harness};
use crate::egui_app::tests::untouched_fields::type_digits;

fn show(h: &mut H, section: usize) {
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Operation(OP.into()));
    st.op_groups.show_only(OpType::Contour, section);
    st.op_tab = section;
    h.run_steps(3);
}

/// The suggestion is of the stored operation, so another tool on the
/// page takes it away until it is applied.
#[test]
fn no_suggestion_stands_beside_a_tool_that_is_not_applied() {
    let mut h = shell_harness();
    show(&mut h, SEC_FEEDS);
    assert!(h.query_by_label_contains("the page has edits that are not applied").is_none());
    h.state_mut().state.op_ui.tool = "another".into();
    h.run_steps(3);
    assert!(h.state().state.has_page_edits());
    assert!(h.query_by_label_contains("the page has edits that are not applied").is_some());
    assert!(h.query_by_label("Suggested speed").is_none() && h.query_by_label("Suggested feed").is_none());
}

/// The recipe has the numbers of the page.
#[test]
fn a_recipe_has_the_edits_of_the_page() {
    let (mut h, library) = recipe_harness("page-edits");
    show(&mut h, SEC_PASSES);
    type_and_enter(&mut h, "0.7");
    assert_eq!((draft(&h), stored(&h) == 0.7), (0.7, false));
    from_context_menu(&mut h, "Browser: Contour1", "Save as Cut Recipe");
    enter_recipe_name(&mut h, "Page");
    click_save_dialog_button(&mut h, "Save");
    let saved = cut_recipe::load(&library).expect("library");
    assert_eq!(saved.iter().map(|r| leave_of(&r.params)).collect::<Vec<_>>(), [0.7]);
}

/// The note of the Auto side is of the Source that the page shows.
#[test]
fn the_auto_side_note_is_of_the_source_on_the_page() {
    let mut h = shell_harness();
    show(&mut h, SEC_GEO);
    if let OpParams::Contour { side, .. } = &mut h.state_mut().state.op_ui.params {
        *side = Side::Auto;
    }
    h.run_steps(3);
    let outside = "Auto -> Outside: the picked rings bound material.";
    assert!(h.query_by_label(outside).is_some(), "the whole source of the seed is cut outside");
    let ui = &mut h.state_mut().state.op_ui;
    (ui.src_kind, ui.geo) = (2, Vec::new());
    h.run_steps(3);
    assert!(h.query_by_label(outside).is_none(), "the picks of the page are not read yet");
    assert!(h.query_by_label("Auto picks the side from the selection at generate.").is_some());
}

/// Each height that a refusal can name has its row on the page of
/// that kind; "Show field" finds it and marks it.
#[test]
fn every_named_height_has_its_row() {
    let keys = ["Clearance Z", "Retract Z", "Bottom Z", "Stepdown", "Top Z (first cut level)"];
    let mut found = 0;
    for (k, info) in KindInfo::ALL.iter().enumerate() {
        for key in keys {
            let mut h = shell_harness();
            show(&mut h, SEC_GEO);
            let st = &mut h.state_mut().state;
            st.op_ui.params = crate::operations::retype(&st.op_ui.params, k);
            let hop = Some(Height::fixed(90.0));
            match &mut st.op_ui.params {
                OpParams::Pocket { retract_z, .. } | OpParams::Adaptive2D { retract_z, .. } | OpParams::Offset2D { retract_z, .. }
                | OpParams::Trace { retract_z, .. } | OpParams::Chamfer2D { retract_z, .. } | OpParams::Circular { retract_z, .. }
                | OpParams::Bore { retract_z, .. } | OpParams::Slot { retract_z, .. } => *retract_z = hop,
                OpParams::Face { top_z, stepdown, .. } => (*top_z, *stepdown) = (hop, Some(1.0)),
                _ => {}
            }
            let Some(label) = refusal_field::want(&h.ctx, OP, info.ty, key) else { continue };
            let (before, _) = (field_find::hits(), field_mark::drawn());
            h.run_steps(5);
            assert_eq!(field_find::hits(), before + 1, "{:?}: the row of {key:?} takes the request", info.ty);
            assert_eq!(field_mark::drawn(), Some(label), "{:?}: {key:?} has the mark", info.ty);
            found += 1;
        }
    }
    assert_eq!(found, 76, "the pairs of a kind and a height that a refusal or a finding names");
}

/// The inch number that the field showed first is the stored number
/// again, also after another edit.
#[test]
fn the_first_inch_number_typed_back_is_the_stored_one() {
    let mut h = shell_harness();
    h.state_mut().state.run(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    show(&mut h, SEC_PASSES);
    if let OpParams::Contour { stock_to_leave, .. } = &mut h.state_mut().state.op_ui.params {
        *stock_to_leave = 0.2;
    }
    h.run_steps(2);
    type_and_enter(&mut h, "0.01");
    assert!((draft(&h) - 0.254).abs() < 1e-9);
    type_and_enter(&mut h, "0.0079");
    assert_eq!(draft(&h).to_bits(), 0.2f64.to_bits());
    type_digits(&mut h, FIELD, 0, "0.008");
    assert!((draft(&h) - 0.2032).abs() < 1e-9, "another number is that number");
}

/// Esc closes the command search and the machine type list first: the edits
/// of the page stay, and the next Esc is the page's.
#[test]
fn escape_of_an_open_search_or_list_leaves_the_edits_of_the_page() {
    for search in [true, false] {
        let mut h = shell_harness();
        show(&mut h, SEC_PASSES);
        type_and_enter(&mut h, "0.7");
        h.run_steps(2);
        let view = &mut h.state_mut().state.ribbon_view;
        if search { view.open_search() } else { view.mode_open = true }
        h.run_steps(3);
        h.key_press(Key::Escape);
        h.run_steps(3);
        let st = &h.state().state;
        assert!(!st.ribbon_view.search_open && !st.ribbon_view.mode_open, "search {search}: it closed");
        assert!(st.has_page_edits(), "search {search}: the edits stay: {}", *st.status);
        h.key_press(Key::Escape);
        h.run_steps(3);
        assert!(!h.state().state.has_page_edits(), "search {search}: this Esc is the page's");
    }
}
