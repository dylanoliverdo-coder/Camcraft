//! #197: the Stock page shows the models' size through the real shell.
//! Provenance: our own page law.

use super::*;

/// #197: the Stock page shows the models' size above the stock fields -
/// the seeded 60 x 60 x 30 block - so stock can be sized against it.
#[test]
fn the_stock_page_shows_the_models_size() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    assert!(
        harness.query_by_label("Models: 60 × 60 × 30 mm").is_some(),
        "the stock page names the seeded block's size"
    );
}

/// Flow slice 6: the size of the stock is the room around the model, with the
/// block it makes under it; the numbers of a fixed block are one choice away.
#[test]
fn the_stock_page_shows_the_room_around_the_model_and_the_block() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    let rect = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect();
    let order = ["Size", "Add sides", "Add top", "Add bottom", "= 64.000 × 64.000 × 34.000 mm", "Workpiece material", "Position and rotation"];
    let tops: Vec<f32> = order.iter().map(|g| rect(&harness, g).top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "the page reads top to bottom: {tops:?}");
    assert!(harness.query_by_label("Apply").is_none() && harness.query_by_label("Length (X)").is_none());
    super::fit_rule::reachable_at_min_window(&mut harness, "Stock page", super::fit_rule::Room::Leaf(Tab::Properties), &["Add sides", "Delete stock"]);
}

/// #1440 review: with no models, the from-model Source group still shows
/// the raw-stock row (here its hint), as it did before the layout tidy.
#[test]
fn the_stock_page_keeps_the_raw_stock_row_with_no_models() {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut harness.state_mut().state;
        st.stock_ui.shape = 2;
        st.ui_target = UiTarget::Stock;
    }
    harness.run();
    assert!(harness.query_by_label("No models to take stock from.").is_some(), "no models");
    assert!(
        harness
            .query_by_label("Make the stock from a model to say whether its source is raw stock only.")
            .is_some(),
        "the raw-stock row shows with no models"
    );
}
