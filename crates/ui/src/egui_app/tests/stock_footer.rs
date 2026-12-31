//! #8276: the Setup home commits stock edits on leaving the field. A
//! vanished block must not leave the old dimensions in the next draft.
//! Provenance: our own stock page and setup commands.

use super::*;

#[path = "stock_confirm.rs"]
mod stock_confirm;
#[path = "stock_hidden_values.rs"]
mod stock_hidden_values;
#[path = "setup_commit_order.rs"]
mod setup_commit_order;
use camcraft_app::stock::StockShape;

#[test]
fn leaving_the_page_and_returning_reads_the_stock_that_landed() {
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    super::untouched_fields::type_digits(&mut h, "Add top", 0, "5");
    h.state_mut().state.ui_target = UiTarget::Wcs;
    h.run_steps(3);
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    assert!(h.query_by_label("= 64.000 × 64.000 × 37.000 mm").is_some());
    assert!(h.state().state.stock_ui.edit.is_none());
}

#[test]
fn typed_values_survive_until_a_stock_is_set_and_reset_when_it_goes() {
    let mut st = State::new();
    st.stock_ui.dx = 73.0;
    st.stock_ui.fit_margin = 1.5;
    st.doc_version += 1;
    st.sync_setup_ui();
    assert_eq!(st.stock_ui.dx, 73.0);
    st.run(CommandKind::SetStock {
        shape: StockShape::Box { dx: 120.0, dy: 90.0, dz: 30.0 },
        pos: [0.0; 3],
        yaw_deg: 0.0,
    });
    st.sync_setup_ui();
    assert_eq!(st.stock_ui.dx, 120.0);
    st.run(CommandKind::Undo);
    st.sync_setup_ui();
    assert_eq!(st.stock_ui.dx, State::new().stock_ui.dx);
    assert_eq!(st.stock_ui.fit_margin, 1.5);
}
