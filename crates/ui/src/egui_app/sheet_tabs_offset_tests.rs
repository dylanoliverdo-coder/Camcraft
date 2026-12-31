//! #5318: the start offset row of the automatic tabs on the Passes tab
//! of the Plasma, Laser and Waterjet Profile pages: it shows only with
//! automatic tabs, a typed length edits the draft, and turning the
//! automatic tabs off returns it to 0.
//! Provenance: our own tests over our own page.

use crate::state::State;
use camcraft_app::operation::{JetTabsOp, OpParams, OpType, TabOverrideOp};
use camcraft_app::waterjet::AutoTabs;
use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::{kittest::Queryable, Harness};

const LABEL: &str = "Automatic tabs start offset";
const KINDS: [OpType; 3] = [OpType::PlasmaProfile, OpType::WaterjetProfile, OpType::LaserProfile];

fn tabs_of(p: &mut OpParams) -> &mut Option<JetTabsOp> {
    match p {
        OpParams::PlasmaProfile(op) => &mut op.tabs,
        OpParams::WaterjetProfile(op) => &mut op.tabs,
        OpParams::LaserProfile(op) => &mut op.tabs,
        _ => panic!("not a sheet profile"),
    }
}

fn page(kind: OpType, tabs: Option<JetTabsOp>) -> Harness<'static, State> {
    let mut state = State::new();
    state.op_ui.params = crate::operations::quick_params(kind.ordinal());
    *tabs_of(&mut state.op_ui.params) = tabs;
    Harness::builder()
        .with_size(Vec2::new(900.0, 1400.0))
        .build_ui_state(move |ui, state: &mut State| super::params_page::params_fields(ui, state, super::op_tabs::SEC_PASSES), state)
}

fn draft(h: &mut Harness<'static, State>) -> JetTabsOp {
    tabs_of(&mut h.state_mut().op_ui.params).clone().expect("tabs on")
}

fn auto() -> JetTabsOp {
    JetTabsOp { width: 2.0, auto: Some(AutoTabs::Count(4)), ..JetTabsOp::default() }
}

/// Type `text` into the number on the offset row and commit it.
fn type_offset(h: &mut Harness<'static, State>, text: &str) {
    let row = h.get_by_label(LABEL).rect();
    let spin = h
        .query_all_by(|n| n.role() == Role::SpinButton)
        .find(|n| (n.rect().center().y - row.center().y).abs() < 12.0)
        .expect("a number on the offset row")
        .rect();
    h.query_all_by(|n| n.role() == Role::SpinButton).find(|n| n.rect() == spin).expect("spin").click();
    h.run();
    h.query_all_by(|n| n.role() == Role::SpinButton)
        .find(|n| (n.rect().top() - spin.top()).abs() < 1.0)
        .expect("editing the offset")
        .type_text(text);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

#[test]
fn each_sheet_profile_page_shows_the_offset_row_only_with_automatic_tabs() {
    for kind in KINDS {
        let manual = JetTabsOp { count: 1, width: 2.0, at: vec![[10.0, 0.0]], ..JetTabsOp::default() };
        let mut h = page(kind, Some(manual));
        h.run();
        assert!(h.query_by_label(LABEL).is_none(), "{kind:?}: no automatic tabs, nothing to move");
        let mut h = page(kind, Some(auto()));
        h.run();
        assert!(h.query_by_label(LABEL).is_some(), "{kind:?}: the offset row shows with automatic tabs");
        assert_eq!(draft(&mut h), auto(), "{kind:?}: drawing the page edits nothing");
        // A contour override's own automatic tabs move too: the row shows.
        let over = TabOverrideOp { near: [5.0, 5.0], auto: Some(AutoTabs::Count(2)) };
        let held = JetTabsOp { count: 1, at: vec![[10.0, 0.0]], auto: None, overrides: vec![over], ..auto() };
        let mut h = page(kind, Some(held));
        h.run();
        assert!(h.query_by_label(LABEL).is_some(), "{kind:?}: an override's automatic tabs take the offset");
    }
}

#[test]
fn a_typed_offset_edits_the_draft_and_no_automatic_tabs_return_it_to_zero() {
    for kind in KINDS {
        let mut h = page(kind, Some(auto()));
        h.run();
        type_offset(&mut h, "12.5");
        assert_eq!(draft(&mut h).start_offset, 12.5, "{kind:?}: the typed length is the draft's offset");
        let mut stale = draft(&mut h);
        stale.auto = None;
        stale.count = 1;
        stale.at = vec![[10.0, 0.0]];
        *tabs_of(&mut h.state_mut().op_ui.params) = Some(stale);
        h.run();
        assert_eq!(draft(&mut h).start_offset, 0.0, "{kind:?}: no automatic tabs, the offset returns to 0");
        assert!(h.query_by_label(LABEL).is_none(), "{kind:?}");
    }
}
