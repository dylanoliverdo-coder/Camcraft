//! #8281 done means 4: the Origin page never shows a compass cell as
//! selected when the origin is not on it. The bracket is drawn from the
//! live cell only: none before a cell placed the origin, none after a
//! typed origin, and the same cell through a turn on its point and a
//! stock change that moves the origin with it.
//! Provenance: our own page law; no vendor material consulted.

use egui_kittest::kittest::Queryable;

use crate::state::CommandKind;

const CELLS: [&str; 9] = ["NW", "N", "NE", "W", "C", "E", "SW", "S", "SE"];

/// The bracketed cells the page shows.
fn bracketed(h: &crate::egui_app::test_harness::Harness<'static, crate::state::State>) -> Vec<&'static str> {
    CELLS.into_iter().filter(|c| h.query_by_label(&format!("[{c}]")).is_some()).collect()
}

#[test]
fn the_page_brackets_a_cell_only_while_the_origin_is_on_it() {
    let mut h = super::page(super::with_stock());
    assert!(bracketed(&h).is_empty(), "no cell placed the origin yet: {:?}", bracketed(&h));
    h.pick_choice("Z level", "Top");
    h.get_by_label("SW").click();
    h.run();
    assert_eq!(bracketed(&h), vec!["SW"], "the clicked cell placed the origin");

    // A turn on the same point keeps the cell.
    let at = [h.state().wcs_ui.x, h.state().wcs_ui.y, h.state().wcs_ui.z];
    h.state_mut().pending.push_back(CommandKind::SetWcs { pos: at, roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 90.0 });
    h.run();
    assert_eq!(bracketed(&h), vec!["SW"], "a turn on the point keeps the cell");

    // A stock change moves the origin with the corner: still the cell.
    h.state_mut().pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 90.0, dy: 30.0, dz: 25.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    h.run();
    assert_eq!(bracketed(&h), vec!["SW"], "the origin followed the corner");

    // A typed origin elsewhere: the page shows no cell as selected.
    h.state_mut().pending.push_back(CommandKind::SetWcs { pos: [1.0, 2.0, 3.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    h.run();
    assert!(bracketed(&h).is_empty(), "the typed origin is on no cell: {:?}", bracketed(&h));
}
