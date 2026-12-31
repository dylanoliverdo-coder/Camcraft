//! #5888 (#1953 page law): the coarse layout of folded side cards. A
//! folded card stays at its own place - its header strip at the open
//! card's top-left, the open card's width - at every window size, the same
//! place on every fold; the view takes the column under it and starts
//! below the strip; the arrow opens the card at that same place.
//! Behaviour (names, state, commands) is in `fold_card`.
//! Provenance: our own layout law over the workspace seam; no HSMWorks
//! material involved.

use super::fold_card::{H, arrow, click_at, fold_both, seeded};
use super::layout::leaf_rect;
use super::*;

fn near(a: egui::Pos2, b: egui::Pos2) -> bool {
    (a - b).length() < 2.0
}

fn at_width(width: f32) -> H {
    let mut h = seeded();
    h.set_size(Vec2::new(width, 768.0));
    h.run_steps(4);
    h
}

#[test]
fn layout_window_folded_cards() {
    for width in [1366.0_f32, 1024.0] {
        let mut h = at_width(width);
        let open: Vec<egui::Rect> =
            [Tab::Browser, Tab::Properties].iter().map(|t| leaf_rect(&h.state().dock, t).expect("open")).collect();
        fold_both(&mut h);
        let view = leaf_rect(&h.state().dock, &Tab::Viewport).expect("the view");
        for (tab, was) in [Tab::Browser, Tab::Properties].iter().zip(&open) {
            let strip = leaf_rect(&h.state().dock, tab).expect("the strip");
            assert!(near(strip.left_top(), was.left_top()), "{width}: {} stays at its place {was:?}: {strip:?}", tab.title());
            assert!((strip.width() - was.width()).abs() < 2.0, "{width}: {} keeps its width: {strip:?}", tab.title());
            assert!(strip.height() < 40.0, "{width}: {} is its header strip: {strip:?}", tab.title());
            assert!(view.top() >= strip.bottom(), "{width}: the view {view:?} starts below the strip {strip:?}");
        }
        assert!(view.left() < open[0].left() + 1.0 && view.right() > open[1].right() - 1.0, "{width}: the view takes the columns: {view:?}");
    }
}

#[test]
fn layout_window_folded_card_same_place_every_time() {
    let mut h = seeded();
    fold_both(&mut h);
    let first = leaf_rect(&h.state().dock, &Tab::Properties).expect("the strip");
    for _ in 0..2 {
        h.state_mut().dock.unfold(&Tab::Properties);
        h.run_steps(4);
        assert!(h.state_mut().dock.fold(&Tab::Properties));
        h.run_steps(4);
        let again = leaf_rect(&h.state().dock, &Tab::Properties).expect("the strip");
        assert!(near(again.left_top(), first.left_top()) && (again.width() - first.width()).abs() < 2.0, "{first:?} then {again:?}");
    }
}

#[test]
fn layout_window_folded_card_opens_at_its_place() {
    let mut h = seeded();
    let open = leaf_rect(&h.state().dock, &Tab::Properties).expect("open");
    fold_both(&mut h);
    let at = arrow(&h, &Tab::Properties);
    click_at(&mut h, at);
    let back = leaf_rect(&h.state().dock, &Tab::Properties).expect("open again");
    assert!(near(back.left_top(), open.left_top()) && near(back.right_bottom(), open.right_bottom()), "{open:?} then {back:?}");
}
