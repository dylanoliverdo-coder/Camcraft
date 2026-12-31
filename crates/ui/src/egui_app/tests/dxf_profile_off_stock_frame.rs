//! #5948 quick pass (frame cost, #2238): the Stock page reads the off-stock
//! warning of a placed DXF profile from its memo on a still frame, and
//! measures again when the profile moves.
//! Provenance: our own structural test; no vendor material consulted.

use super::dxf_profile::{bytes, place, stock_only};
use super::*;
use crate::off_stock_memo::off_stock_builds;

#[test]
fn a_still_stock_page_measures_no_off_stock_warning_and_a_move_measures_again() {
    let mut h = stock_only();
    h.state_mut().state.ui_target = UiTarget::Stock;
    // The open GUIDE line ends at (80, 10): 30 mm past +X (50) on the 100 x 50 stock.
    place(&mut h, bytes("plate.dxf", Some(4)), None);
    h.run();
    assert!(h.query_by_label("profile 'plate' extends 30 mm off the stock top").is_some());

    let b0 = off_stock_builds();
    h.run_steps(5);
    assert_eq!(off_stock_builds() - b0, 0, "a still Stock page measures nothing");
    assert!(h.query_by_label("profile 'plate' extends 30 mm off the stock top").is_some());

    // Moved to (-60, -10): X in [-60, 20], 10 mm off -X.
    let b1 = off_stock_builds();
    h.state_mut().state.pending.push_back(CommandKind::MoveSketch { name: "plate".into(), x: -60.0, y: -10.0, angle_deg: 0.0 });
    h.run();
    assert!(off_stock_builds() - b1 >= 1, "the move is measured");
    assert!(h.query_by_label("profile 'plate' extends 10 mm off the stock top").is_some());

    let b2 = off_stock_builds();
    h.run_steps(5);
    assert_eq!(off_stock_builds() - b2, 0, "a still frame after the move measures nothing");
}
