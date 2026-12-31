//! #7018: the tip of a setup in the Browser reads the stock size (fitted or set) in
//! the document's units, and keeps "not set" for no stock.
//! Gate map: covers ui::egui_app::browser_stock_dims, browser_tree stock row.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::units::Unit;

use crate::egui_app::panes;
use crate::state::{CommandKind, State};

/// The part measures 150 x 19 x 66.5 mm (the size of the report).
fn part() -> State {
    let mut st = State::new();
    st.history.execute(&st.world, ImportModel::from_mesh("Part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(150.0, 19.0, 66.5))));
    st.doc_version += 1;
    st
}

/// The stock line of the first setup's facts.
fn stock_suffix(st: &State) -> String {
    let (rows, leaves) = panes::browser_rows(st);
    let tip = crate::egui_app::browser_kit::row_tip(&rows[0], &leaves[0]);
    tip.lines().find_map(|l| l.strip_prefix("Stock: ").map(str::to_owned)).expect("a stock line")
}

fn fit(st: &mut State, margin: f64) {
    st.pending.push_back(CommandKind::StockFit { margin, shape: 0 });
    st.drain_actions();
}

#[test]
fn a_fitted_stock_shows_its_size_in_mm_and_inches() {
    let mut st = part();
    assert_eq!(stock_suffix(&st), "not set", "no stock keeps the unset word");
    fit(&mut st, 2.0);
    assert_eq!(stock_suffix(&st), "154 × 23 × 70.5 mm");
    st.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    st.drain_actions();
    // 154 / 25.4 = 6.0630, 23 / 25.4 = 0.9055, 70.5 / 25.4 = 2.7756.
    assert_eq!(stock_suffix(&st), "6.063 × 0.9055 × 2.7756 in");
}

#[test]
fn a_resize_and_its_undo_move_the_text() {
    let mut st = part();
    fit(&mut st, 2.0);
    fit(&mut st, 5.0);
    assert_eq!(stock_suffix(&st), "160 × 29 × 76.5 mm");
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    assert_eq!(stock_suffix(&st), "154 × 23 × 70.5 mm", "undo gives the old size back");
}

#[test]
fn a_still_frame_builds_the_text_once() {
    let mut st = part();
    fit(&mut st, 2.0);
    let _ = stock_suffix(&st);
    let built = st.stock_dims.builds.get();
    for _ in 0..5 {
        let _ = stock_suffix(&st);
    }
    assert_eq!(st.stock_dims.builds.get(), built, "a still frame builds nothing");
    fit(&mut st, 3.0);
    let _ = stock_suffix(&st);
    assert!(st.stock_dims.builds.get() > built, "a changed stock builds the text again");
}

/// With a missing machine the tip says that first; the size is still there.
#[test]
fn the_size_stands_beside_the_missing_machine() {
    let mut st = part();
    fit(&mut st, 2.0);
    let (rows, leaves) = panes::browser_rows(&st);
    let tip = crate::egui_app::browser_kit::row_tip(&rows[0], &leaves[0]);
    assert!(tip.starts_with("No machine - see Issues\n") && tip.contains("154 × 23 × 70.5 mm"), "{tip}");
}
