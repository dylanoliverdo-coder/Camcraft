//! #6300 (UI audit #6292, group B): the Sinker Burn page keeps no reason
//! line; the measured-wear refusal and a condition id that the machine does
//! not state are rows of the Issues card, each with a working fix (open the
//! operation's page). The Wire Contour's compensation refusal is pinned in
//! `wire_page_tests`.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::egui_app::issues_card (edm_reasons) and
//! ui::egui_app::sinker_page.

use crate::egui_app::dialog_tests::{face, opened};
use crate::egui_app::issues_card::rows::{Fix, Level, collect};
use crate::state::State;
use camcraft_app::operation::OpParams;

fn sinker_state() -> State {
    let mut st = opened(face());
    let load = camcraft_app::commands::LoadMachine::new(&st.world, "synth.mch".into(), Some(crate::egui_app::sinker_machine_tests::sinker())).expect("mounts");
    st.history.execute(&st.world, load);
    let k = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Sinker Burn").expect("the kind");
    st.op_ui.params = crate::operations::retype(&st.op_ui.params, k);
    st
}

fn draft(st: &mut State, f: impl FnOnce(&mut camcraft_app::operation::SinkerBurnOp)) {
    let OpParams::SinkerBurn(p) = &mut st.op_ui.params else { panic!("sinker draft") };
    f(p);
}

#[test]
fn a_missing_condition_and_a_refused_wear_are_issues_rows() {
    let mut st = sinker_state();
    let name = st.op_ui.name.clone();
    draft(&mut st, |p| p.condition = "S1".into());
    let clean = collect(&st);
    assert!(clean.iter().all(|r| !r.cause.contains("states no condition") && !r.cause.contains("wear")), "{clean:?}");

    draft(&mut st, |p| p.condition = "NOPE".into());
    let rows = collect(&st);
    let row = rows.iter().find(|r| r.cause.contains("states no condition with id \"NOPE\"")).unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!((row.level, &row.fix), (Level::Failed, &Fix::Open(name.clone())));

    draft(&mut st, |p| {
        p.condition = "S1".into();
        p.wear_lost = Some(0.5);
        p.wear_over = None;
    });
    let rows = collect(&st);
    let row = rows.iter().find(|r| r.cause.contains("measured electrode wear needs both")).unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!((row.level, &row.fix), (Level::Failed, &Fix::Open(name)));
}

#[test]
fn the_sinker_page_prints_no_reason_line() {
    let mut st = sinker_state();
    draft(&mut st, |p| p.condition = "NOPE".into());
    st.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    let mut h = crate::egui_app::dialog_tests::page(st);
    h.run();
    use egui_kittest::kittest::Queryable;
    assert!(h.query_by_label_contains("states no condition").is_none(), "the reason is not on the page");
    assert!(h.query_by_label("Condition gap").is_some(), "the readout rows stay, with their state word");
}
