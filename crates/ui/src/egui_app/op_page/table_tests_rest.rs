//! The table of the operation page for the last milling kinds (flow slice
//! 18c): 2D Offset, Trochoidal slot and Slot undercut, one control for each
//! field of the draft.
//! Gate map: covers ui::egui_app::op_page (table, summary).
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::{OpParams, OpType, SlotUndercutOp, seed_params};

use super::super::super::{GroupId, PAGES, SEC_LEADS, page_of};
use super::super::each_field_has_a_control;
use super::at;

/// Flow slice 18c: the fields of a 2D Offset, with no rest pattern.
#[test]
fn each_field_of_an_offset_has_a_control() {
    let OpParams::Offset2D {
        stepover: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        entry: _,
        helix_radius: _,
        links: _,
        blend_turns: _,
        blend_radius: _,
        corner_relief: _,
        tilt: _,
        pass_start: _,
        picks: _,
    } = seed_params(OpType::Offset2D.ordinal())
    else {
        panic!("the seed of a 2D Offset is a 2D Offset");
    };
    let names = [
        "stepover", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "climb", "entry",
        "helix_radius", "links", "blend_turns", "blend_radius", "corner_relief", "tilt", "pass_start", "picks",
    ];
    each_field_has_a_control(OpType::Offset2D, "offset2_d", &names);
    assert_eq!(at(OpType::Offset2D, "picks.start"), Some((GroupId::Leads, "Start")));
}

/// Flow slice 18c: the fields of a Trochoidal slot, the file's return and
/// lift included.
#[test]
fn each_field_of_a_trochoidal_slot_has_a_control() {
    let OpParams::TrochoidalSlot {
        a: _,
        b: _,
        width: _,
        loop_width: _,
        step: _,
        max_engagement: _,
        ret: _,
        smoothing: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        return_feed: _,
        plunge_feed: _,
        climb: _,
        picks: _,
    } = seed_params(OpType::TrochoidalSlot.ordinal())
    else {
        panic!("the seed of a Trochoidal slot is a Trochoidal slot");
    };
    let names = [
        "a", "b", "width", "loop_width", "step", "max_engagement", "ret", "smoothing", "stock_to_leave", "clearance_z", "retract_z", "top_z",
        "bottom_z", "stepdown", "feed", "return_feed", "plunge_feed", "climb", "picks",
    ];
    each_field_has_a_control(OpType::TrochoidalSlot, "trochoidal_slot", &names);
    let k = OpType::TrochoidalSlot;
    assert_eq!(at(k, "return_feed"), Some((GroupId::Tool, "Return feed")), "the return feed is a feed");
    assert_eq!(at(k, "picks.equal_steps"), Some((GroupId::Heights, "Equal depth steps")));
    assert_eq!(at(k, "picks.path.start"), Some((GroupId::Leads, "Start")));
}

/// Flow slice 18c: the fields of a Slot undercut.
#[test]
fn each_field_of_a_slot_undercut_has_a_control() {
    let OpParams::SlotUndercut(SlotUndercutOp {
        a: _,
        b: _,
        bulge: _,
        width: _,
        run_in: _,
        neck_slot: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepover: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        picks: _,
    }) = seed_params(OpType::SlotUndercut.ordinal())
    else {
        panic!("the seed of a Slot undercut is a Slot undercut");
    };
    let names = [
        "a", "b", "bulge", "width", "run_in", "neck_slot", "clearance_z", "retract_z", "top_z", "bottom_z", "stepover", "feed", "plunge_feed",
        "climb", "picks",
    ];
    each_field_has_a_control(OpType::SlotUndercut, "slot_undercut", &names);
    assert!(page_of(OpType::SlotUndercut).is_some_and(|p| p.group(SEC_LEADS).is_none()));
}

/// Flow slice 18: every 2D and 3D milling kind is on the page; the
/// multi-axis, turning, wire, sheet and probing kinds keep their tab page.
#[test]
fn the_milling_kinds_are_on_the_page() {
    use OpType as K;
    let milling = [
        K::Face, K::Contour, K::Pocket, K::Slot, K::Trace, K::Adaptive2D, K::Offset2D, K::Engrave, K::Chamfer2D, K::Circular, K::Thread, K::Drill,
        K::Bore, K::Pocket3D, K::Finish3D, K::Deburr, K::TrochoidalSlot, K::SlotUndercut, K::VCarve,
    ];
    for kind in milling {
        assert!(page_of(kind).is_some(), "{kind:?} is on the page");
    }
    assert_eq!(PAGES.len(), milling.len(), "only the milling kinds");
}

/// F3 (stage 3b review): a Pocket whose strategy is Adaptive (from a file
/// or an agent) reads "Adaptive" on its folded Passes line, not "Auto".
#[test]
fn an_adaptive_pocket_reads_by_its_own_name() {
    let mut params = seed_params(OpType::Pocket.ordinal());
    let OpParams::Pocket { strategy, .. } = &mut params else { panic!("the seed of a Pocket is a Pocket") };
    *strategy = camcraft_app::machining2d::PocketStrategy::Adaptive;
    let mut state = crate::state::State::new();
    state.op_ui.params = params;
    let line = super::super::super::summary::pocket_passes(&state);
    assert!(line.starts_with("Adaptive"), "{line}");
}

/// #3325 rework: the Pocket's folded Leads line says "start picked" once
/// a start point is stored, as the other region kinds' lines say.
#[test]
fn a_pocket_with_a_start_pick_says_picked() {
    let mut params = seed_params(OpType::Pocket.ordinal());
    let OpParams::Pocket { picks, .. } = &mut params else { panic!("the seed of a Pocket is a Pocket") };
    picks.start = vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(10.0, 10.0))];
    let mut state = crate::state::State::new();
    state.op_ui.params = params;
    let line = super::super::super::summary::pocket_leads(&state);
    assert!(line.ends_with("start picked"), "{line}");
    let mut plain = crate::state::State::new();
    plain.op_ui.params = seed_params(OpType::Pocket.ordinal());
    let plain_line = super::super::super::summary::pocket_leads(&plain);
    assert!(plain_line.ends_with("start automatic"), "{plain_line}");
}
