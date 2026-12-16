//! #6300 (UI audit #6292, group B): the Align to Z plane section of the
//! Model page shows a state word; each reason is a row of the Issues card.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::egui_app::model_align_row and ui::egui_app::issues_card
//! (page_reasons).

use super::*;
use crate::egui_app::issues_card::rows::{Fix, Level, collect};

#[test]
fn the_refusal_of_a_pick_is_an_issues_row_and_not_a_page_line() {
    let mut h = tilted_block();
    click(&mut h, "Pick a face");
    h.run_steps(2);
    // An empty pick: Apply is off and the reason is a Note row.
    let rows = collect(&h.state().state);
    assert!(rows.iter().any(|r| r.level == Level::Note && r.cause.contains("cannot apply") && r.fix == Fix::ShowModel("Block".into())), "{rows:?}");
    // A refused pick (an edge): a Failed row with the reason.
    let edge = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Block").expect("Block");
        let f = model::features_of(&st.world, &e).expect("features");
        let id = feature::chains(&f).first().map(|c| c.id).expect("an edge");
        GeoSel { entity: "Block".into(), feature: FeatureSel::Chain(id) }
    };
    let st = &mut h.state_mut().state;
    model_align_pick::arm(st, "Block");
    model_align_pick::take(st, edge);
    h.run_steps(2);
    let rows = collect(&h.state().state);
    assert!(rows.iter().any(|r| r.level == Level::Failed && r.cause.contains("was not taken") && r.cause.contains("is an edge")), "{rows:?}");
    // The page line is the word; the status line keeps the transient pick refusal.
    assert!(h.query_by_label_contains("Not taken - see Issues").is_some());
    assert!(h.query_by_label_contains("Not taken: ").is_none());
}

#[test]
fn leaving_the_model_page_drops_the_rows() {
    let mut h = tilted_block();
    click(&mut h, "Pick a face");
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Wcs);
    h.run_steps(2);
    let rows = collect(&h.state().state);
    assert!(rows.iter().all(|r| !r.cause.contains("to Z plane")), "{rows:?}");
}
