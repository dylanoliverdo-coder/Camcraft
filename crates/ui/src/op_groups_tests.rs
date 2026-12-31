//! Unit tests of the fold-group view state (#5502).

use camcraft_app::operation::OpType;

use super::{OpGroups, plan_b};

#[test]
fn the_kinds_of_the_page_table_draw_the_plan_b_page() {
    // Flow slices 11 to 18: the Contour pilot, then the milling kinds.
    for kind in crate::egui_app::op_page::table::PAGES.iter().map(|p| p.kind) {
        assert!(plan_b(kind), "{kind:?}");
    }
    assert!(plan_b(OpType::Contour) && plan_b(OpType::Face));
    for kind in [OpType::MultiAxisRough, OpType::Swarf, OpType::PlasmaProfile] {
        assert!(!plan_b(kind), "{kind:?} keeps its tab page");
    }
}

#[test]
fn geometry_of_the_contour_is_open_on_first_show() {
    let g = OpGroups::default();
    assert!(g.is_open(OpType::Contour, 0));
    for sec in 1..7 {
        assert!(!g.is_open(OpType::Contour, sec), "section {sec}");
    }
    assert!(!g.is_open(OpType::MultiAxisRough, 0), "the mask is per kind");
}

#[test]
fn sync_tab_opens_a_new_section_once_and_keeps_the_others() {
    let mut g = OpGroups::default();
    assert_eq!(g.sync_tab(OpType::Contour, 0), Some(0), "the first frame syncs");
    assert_eq!(g.sync_tab(OpType::Contour, 0), None, "the same tab again is no change");
    assert_eq!(g.sync_tab(OpType::Contour, 3), Some(3));
    assert!(g.is_open(OpType::Contour, 3));
    assert!(g.is_open(OpType::Contour, 0), "revealing a section folds no other");
    g.set_open(OpType::Contour, 3, false);
    assert_eq!(g.sync_tab(OpType::Contour, 3), None, "a fold survives a resync of the same tab");
    assert!(!g.is_open(OpType::Contour, 3));
}

#[test]
fn mark_seen_stops_the_next_sync() {
    let mut g = OpGroups::default();
    g.set_open(OpType::Contour, 2, true);
    g.mark_seen(OpType::Contour, 2);
    assert_eq!(g.sync_tab(OpType::Contour, 2), None);
}

#[test]
fn show_only_and_fold_all_act_on_one_kind() {
    let mut g = OpGroups::default();
    g.set_open(OpType::Pocket, 1, true);
    g.show_only(OpType::Contour, 4);
    assert!(g.is_open(OpType::Contour, 4));
    assert!(!g.is_open(OpType::Contour, 0));
    assert!(g.is_open(OpType::Pocket, 1), "another kind's mask is kept");
    assert_eq!(g.sync_tab(OpType::Contour, 4), None, "show_only marks the section synced");
    g.fold_all(OpType::Contour, 4);
    for sec in 0..7 {
        assert!(!g.is_open(OpType::Contour, sec), "section {sec}");
    }
    assert_eq!(g.sync_tab(OpType::Contour, 4), None, "fold_all marks the tab synced");
    assert!(g.is_open(OpType::Pocket, 1));
}

#[test]
fn set_open_twice_is_one_entry() {
    let mut g = OpGroups::default();
    g.set_open(OpType::Contour, 5, true);
    g.set_open(OpType::Contour, 5, true);
    g.set_open(OpType::Contour, 5, false);
    assert!(!g.is_open(OpType::Contour, 5));
}
