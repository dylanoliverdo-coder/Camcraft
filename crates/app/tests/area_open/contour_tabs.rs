//! #5611 review: a 2D Contour on an open boundary cuts no tabs, whatever its Tab count, and its
//! path says so. With Bottom Z under the stock's bottom it does not carry the note of a tab that
//! counts from the stock's bottom: that note is for a path that has tabs.
//! Gate map: covers app::operation (generate, tab_stock, contour_open).
//! Provenance: this suite's original block fixture; no vendor material consulted.

use super::*;

/// The block's north rim edge as an open boundary, cut 1 mm under the stock's bottom (Z 0) with
/// `tab_count` tabs 6 wide and 1.5 high asked for.
fn open_pass(tab_count: u32) -> Toolpath {
    let world = block_world();
    let top = top_face(&world, "part", 10.0);
    let north = rim_edge(&world, |q| (q[1] - 20.0).abs() < 1e-9);
    let area = AreaControls { open: Some(OpenBoundary { picks: pick("part", north), side: ChainSide::Outside }), ..Default::default() };
    let mut params = contour(10.0, -1.0, Side::Auto);
    if let OpParams::Contour { tab_count: n, tab_width, tab_height, .. } = &mut params {
        *n = tab_count;
        *tab_width = 6.0;
        *tab_height = 1.5;
    }
    let (t, warns) = run(&world, &op(sel("part", top), params, area)).expect("the open pass generates");
    assert_eq!(warns, 0, "{:?}", t.notes);
    t
}

#[test]
fn an_open_boundary_cuts_no_tab_and_its_path_says_so() {
    let t = open_pass(4);
    // The whole edge is cut at Bottom Z: one pass, with no gap for a tab.
    let low: Vec<&camcraft_app::cl::Move> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z < 1.0 && m.to.z < 1.0).collect();
    assert_eq!(low.len(), 1, "one pass under Z 1: {low:?}");
    let m = low[0];
    assert!((m.from.z + 1.0).abs() < EPS && (m.to.z + 1.0).abs() < EPS, "at Bottom Z: {m:?}");
    assert!((m.from.x - m.to.x).abs() >= 40.0 - EPS, "the full edge: {m:?}");
    // The path names no tab it does not cut, and says that none is cut.
    assert!(!t.notes.iter().any(|n| n.contains("each tab's top is at")), "{:?}", t.notes);
    assert!(t.notes.iter().any(|n| n.starts_with("tabs: none are cut") && n.contains("Tab count 4")), "{:?}", t.notes);
}

#[test]
fn an_open_boundary_with_no_tabs_asked_for_carries_no_tab_note() {
    let t = open_pass(0);
    assert!(!t.notes.iter().any(|n| n.starts_with("tabs:")), "{:?}", t.notes);
}
