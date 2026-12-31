//! Gate map: covers ui::egui_app::lead_page, ui::egui_app::kind_editors,
//! ui::egui_app::heights_page, ui::interact.
//! Provenance: our own structural regression of issue #3318.

use super::*;
use camcraft_app::links::Link;
use camcraft_app::operation::{KindInfo, OpType, seed_params};

fn roughing(ty: OpType, retract: Option<Height>) -> OpParams {
    let kind = KindInfo::ALL.iter().position(|kind| kind.ty == ty).expect("roughing kind");
    let mut params = seed_params(kind);
    match &mut params {
        OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, links, .. }
        | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, links, .. } => {
            *clearance_z = Height::fixed(30.0);
            *retract_z = retract;
            *top_z = Height::fixed(20.0);
            *bottom_z = Height::fixed(5.0);
            links.level = Link::Retract;
            links.pass = Link::Retract;
        }
        other => panic!("roughing kind expected, got {other:?}"),
    }
    params
}

fn assert_link_planes(ty: OpType, hop: bool) {
    let params = roughing(ty, hop.then(|| Height::fixed(25.0)));
    let mut heights = heights_tab(opened(params.clone()));
    heights.run();
    assert!(heights.query_by_label("Clearance Z").is_some());
    assert_eq!(heights.query_by_label("Retract Z").is_some(), hop);
    let rows = super::super::heights_key::rows(heights.state());
    assert!(rows.iter().any(|row| row.name == "Clearance" && row.value == "Z +30.000 mm"), "{rows:?}");
    assert_eq!(rows.iter().find(|row| row.name == "Retract").map(|row| row.value.as_str()), hop.then_some("Z +25.000 mm"));

    let labels = crate::interact::height_plane_labels(heights.state(), 4.0 / 3.0);
    assert!(labels.iter().any(|(_, _, name)| *name == "Clearance"), "{labels:?}");
    assert_eq!(labels.iter().any(|(_, _, name)| *name == "Retract"), hop, "{labels:?}");

    let mut leads = Harness::builder()
        .with_size(Vec2::new(600.0, 1200.0))
        .build_ui_state(
            |ui, state: &mut State| super::super::params_page::params_fields(ui, state, super::super::op_tabs::SEC_LEADS),
            opened(params.clone()),
        );
    leads.run();
    let expected = if hop { "Retract plane" } else { "Clearance plane (hop off)" };
    assert_eq!(combos_showing(&leads, expected), 2, "both links name the effective height plane");
    assert_eq!(combos_showing(&leads, "Retract plane"), if hop { 2 } else { 0 });
    assert_eq!(leads.state().op_ui.params, params, "drawing must preserve the stored link choice");
    assert!(leads.state().pending.is_empty());
    match &mut leads.state_mut().op_ui.params {
        OpParams::Offset2D { links, .. } | OpParams::Adaptive2D { links, .. } => links.pass = Link::KeepDown,
        other => panic!("roughing kind expected, got {other:?}"),
    }
    leads.run();
    leads.ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    leads.get_by_label("Max stay-down distance").hover();
    leads.run_steps(2);
    let fallback = if hop {
        "every other link lifts to the retract plane"
    } else {
        "every other link lifts to Clearance Z because Hop below clearance is off"
    };
    assert!(leads.query_by_label_contains(fallback).is_some(), "the Keep down fallback names its plane");
}

#[test]
fn offset_retract_links_name_the_visible_plane() {
    assert_link_planes(OpType::Offset2D, false);
    assert_link_planes(OpType::Offset2D, true);
}

#[test]
fn adaptive_retract_links_name_the_visible_plane() {
    assert_link_planes(OpType::Adaptive2D, false);
    assert_link_planes(OpType::Adaptive2D, true);
}

/// Click the one combo whose selected text is `text`.
fn open_combo(h: &Harness<'static, State>, text: &str) {
    h.query_all_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(text)).next().expect("a combo showing the text").click();
}

/// #6548: the 2D Contour offers `Auto` between levels (its new default) and
/// the link between passes does not. Picking another word through the combo
/// keeps the choice.
#[test]
fn contour_between_levels_offers_auto_and_between_passes_does_not() {
    let params = seed_params(KindInfo::ALL.iter().position(|kind| kind.ty == OpType::Contour).expect("contour kind"));
    assert_eq!(params.links().map(|l| l.level), Some(Link::Auto), "a new Contour starts on Auto");
    let mut leads = Harness::builder()
        .with_size(Vec2::new(600.0, 1200.0))
        .build_ui_state(
            |ui, state: &mut State| super::super::params_page::params_fields(ui, state, super::super::op_tabs::SEC_LEADS),
            opened(params.clone()),
        );
    leads.run();
    let autos = combos_showing(&leads, "Auto");
    assert_eq!(leads.state().op_ui.params, params, "drawing must preserve the stored link choice");
    // The level link is one of the combos that show Auto; the pass link is not.
    leads.state_mut().op_ui.params.links_mut().expect("links").level = Link::Clearance;
    leads.run();
    assert_eq!(combos_showing(&leads, "Auto"), autos - 1, "the level link showed Auto");
    open_combo(&leads, "Clearance plane");
    leads.run();
    leads.get_by_label("Keep down").click();
    leads.run();
    assert_eq!(leads.state().op_ui.params.links().map(|l| l.level), Some(Link::KeepDown));
    // Open the level list again: it offers Auto (one more label); the pass list does not.
    let closed = leads.query_all_by_label("Auto").count();
    open_combo(&leads, "Keep down");
    leads.run();
    assert_eq!(leads.query_all_by_label("Auto").count(), closed + 1, "the open level list offers Auto");
    // A fresh page: the pass list offers Keep down but not Auto.
    let mut passes = Harness::builder()
        .with_size(Vec2::new(600.0, 1200.0))
        .build_ui_state(
            |ui, state: &mut State| super::super::params_page::params_fields(ui, state, super::super::op_tabs::SEC_LEADS),
            opened(params),
        );
    passes.run();
    let closed = passes.query_all_by_label("Auto").count();
    open_combo(&passes, "Retract plane");
    passes.run();
    assert_eq!(passes.query_all_by_label("Keep down").count(), 1, "the pass list is open");
    assert_eq!(passes.query_all_by_label("Auto").count(), closed, "the pass list does not offer Auto");
}
