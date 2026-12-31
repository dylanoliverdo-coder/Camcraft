//! Flow v1 design 2.4 (a page never scrolls at the default sizes) on the
//! Setup page: at 1366x768 with Stock and Workholding opened, a vise and
//! parallels placed, the vise's row stands inside the visible page
//! (the group opened first folds when both do not fit).
//! Provenance: our own page law; no vendor material.

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, CreateSetup, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::*;
use crate::setup_groups::HomeGroup;
use crate::state::{FixtureLibDialog, SetupPage};

type H = Harness<'static, ShellUi>;

/// The owner's job: a 64 x 53.72 x 29 stock in a 125 mm vise on 5 mm of
/// parallels, the Setup page open with Stock, then Workholding.
fn setup_page() -> H {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    st.history.execute(&st.world, CreateSetup::new(&st.world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(-32.0, -26.86, -7.0), ..Default::default() };
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 }, at).expect("stock");
    st.history.execute(&st.world, stock);
    st.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    st.drain_actions();
    let Some(FixtureLibDialog::Vise(d)) = &st.fixture_lib else { panic!("the vise dialog") };
    let place = super::super::fixture_vise_dialog::place_command(d);
    st.pending.push_back(place);
    st.drain_actions();
    let vise = camcraft_app::fixture::tagged(&st.world, Some("Setup1")).into_iter().next().map(|(n, _)| n).expect("the vise");
    let params = Accessory::default_of("parallels").expect("parallels");
    let placement = AccessoryPlacement::UnderStockInVise { vise, above: 5.0 };
    st.pending.push_back(CommandKind::InsertAccessory { setup: Some("Setup1".into()), params, placement });
    st.drain_actions();
    st.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Settings);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).with_pixels_per_point(1.0).build_ui_state(frame, sh);
    h.run_steps(3);
    for g in [HomeGroup::Stock, HomeGroup::Workholding] {
        h.state_mut().state.setup_groups.set_open(g, true);
        h.run_steps(3);
    }
    h
}

#[test]
fn the_vise_row_stands_inside_the_page_with_stock_and_workholding_opened() {
    let h = setup_page();
    let card = h.state().dock.rect_of(&Tab::Properties).expect("the Properties card");
    let vises = h.query_all_by_label_contains("Vise").map(|n| n.rect()).filter(|r| r.is_positive() && card.x_range().contains(r.center().x)).collect::<Vec<_>>();
    assert!(vises.iter().any(|r| card.contains_rect(*r)), "no row of the vise is inside the page {card:?}: {vises:?}");
}
