//! The table of the operation page for the kinds after the 2D Adaptive
//! (flow slices 17 and 18): one control for each field of the draft.
//! Gate map: covers ui::egui_app::op_page (table, summary).
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::{OpParams, OpType, seed_params};

use super::super::{ChangedField, GroupId, page_of};
use super::each_field_has_a_control;

/// The group and the label of the control of `path` on the page of `kind`.
fn at(kind: OpType, path: &str) -> Option<(GroupId, &'static str)> {
    page_of(kind).and_then(|p| p.control(ChangedField::Param(path))).map(|(g, c)| (g.id, c.label))
}

/// Flow slice 17: the fields of a 3D Finish, with no rest pattern.
#[test]
fn each_field_of_a_finish3d_has_a_control() {
    let OpParams::Finish3D {
        pattern: _,
        stock_to_leave: _,
        direction_angle: _,
        stepover: _,
        tolerance: _,
        chord_tolerance: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        ramp: _,
        min_step: _,
        ramp_angle: _,
        entry_ramp: _,
        steep_stepover: _,
        pencil_reference: _,
        fill_openings: _,
        gap_link: _,
        waterlines: _,
        stepdown: _,
        pass_start: _,
        holder_tilt: _,
        picks: _,
        boundary_pass: _,
        boundary_feed: _,
    } = seed_params(OpType::Finish3D.ordinal())
    else {
        panic!("the seed of a 3D Finish is a 3D Finish");
    };
    let names = [
        "pattern", "stock_to_leave", "direction_angle", "stepover", "tolerance", "chord_tolerance", "clearance_z", "retract_z", "top_z", "bottom_z", "feed",
        "plunge_feed", "climb", "ramp", "min_step", "ramp_angle", "entry_ramp", "steep_stepover", "pencil_reference", "fill_openings",
        "gap_link", "waterlines", "stepdown", "pass_start", "holder_tilt", "picks", "boundary_pass", "boundary_feed",
    ];
    each_field_has_a_control(OpType::Finish3D, "finish3d", &names);
    let k = OpType::Finish3D;
    assert_eq!(at(k, "tolerance"), Some((GroupId::Passes, "Cusp height")), "the cusp height is a pass value");
    assert_eq!(at(k, "chord_tolerance"), Some((GroupId::Accuracy, "Chord tolerance")), "one name on each page");
    assert_eq!(at(k, "pattern"), Some((GroupId::Passes, "Pattern")));
    assert_eq!(at(k, "picks.start"), Some((GroupId::Geometry, "Start")), "no Entry and exit group: the start sits on Geometry");
    let page = page_of(k).expect("the 3D Finish page");
    assert!(page.group(super::super::SEC_LEADS).is_none());
}

/// Flow slice 18a: the fields of a Slot, with no rest pattern.
#[test]
fn each_field_of_a_slot_has_a_control() {
    let OpParams::Slot {
        a: _,
        b: _,
        width: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        stepover: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        entry: _,
        helix_radius: _,
        blend_turns: _,
        blend_radius: _,
        links: _,
        tilt: _,
        extend_start: _,
        extend_end: _,
        floor_radius: _,
        picks: _,
    } = seed_params(OpType::Slot.ordinal())
    else {
        panic!("the seed of a Slot is a Slot");
    };
    let names = [
        "a", "b", "width", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "stepover", "feed", "plunge_feed", "climb",
        "entry", "helix_radius", "blend_turns", "blend_radius", "links", "tilt", "extend_start", "extend_end", "floor_radius", "picks",
    ];
    each_field_has_a_control(OpType::Slot, "slot", &names);
    assert_eq!(at(OpType::Slot, "a.y"), Some((GroupId::Geometry, "A Y")), "the ends are geometry");
    assert_eq!(at(OpType::Slot, "picks.start"), Some((GroupId::Leads, "Start")));
}

/// Flow slice 18a: the fields of a Circular, with no rest pattern.
#[test]
fn each_field_of_a_circular_has_a_control() {
    let OpParams::Circular {
        center: _,
        radius: _,
        vault: _,
        pass_start: _,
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
        tilt: _,
        picks: _,
    } = seed_params(OpType::Circular.ordinal())
    else {
        panic!("the seed of a Circular is a Circular");
    };
    let names = [
        "center", "radius", "vault", "pass_start", "stepover", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown",
        "feed", "plunge_feed", "climb", "entry", "helix_radius", "links", "tilt", "picks",
    ];
    each_field_has_a_control(OpType::Circular, "circular", &names);
    assert_eq!(at(OpType::Circular, "center.y"), Some((GroupId::Geometry, "Center Y")));
}

/// Flow slice 18a: the fields of a Bore, with no rest pattern.
#[test]
fn each_field_of_a_bore_has_a_control() {
    let OpParams::Bore {
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stock_to_leave: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        tolerance: _,
        holes: _,
        links: _,
        break_through: _,
        strategy: _,
        pass_start: _,
        entry: _,
        picks: _,
    } = seed_params(OpType::Bore.ordinal())
    else {
        panic!("the seed of a Bore is a Bore");
    };
    let names = [
        "clearance_z", "retract_z", "top_z", "bottom_z", "stock_to_leave", "stepdown", "feed", "plunge_feed", "climb", "tolerance", "holes", "links",
        "break_through", "strategy", "pass_start", "entry", "picks",
    ];
    each_field_has_a_control(OpType::Bore, "bore", &names);
    assert_eq!(at(OpType::Bore, "top_z"), Some((GroupId::Heights, "R plane (feed starts here)")), "the feed height is a height");
    assert_eq!(at(OpType::Bore, "entry"), Some((GroupId::Leads, "Type")));
}

/// Flow slice 18a: the fields of a Thread, with no rest pattern.
#[test]
fn each_field_of_a_thread_has_a_control() {
    let OpParams::Thread {
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        infeed: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        holes: _,
        pitch: _,
        hand: _,
        external: _,
        passes: _,
        break_through: _,
        insert: _,
        picks: _,
    } = seed_params(OpType::Thread.ordinal())
    else {
        panic!("the seed of a Thread is a Thread");
    };
    let names = [
        "clearance_z", "retract_z", "top_z", "bottom_z", "infeed", "feed", "plunge_feed", "climb", "holes", "pitch", "hand", "external", "passes",
        "break_through", "insert", "picks",
    ];
    each_field_has_a_control(OpType::Thread, "thread", &names);
    let k = OpType::Thread;
    assert_eq!(at(k, "passes.spindle_reverse"), Some((GroupId::Tool, "Spindle")), "the spindle rows sit with the feeds");
    assert_eq!(at(k, "passes.finish"), Some((GroupId::Passes, "Finishing pass depth")));
    assert_eq!(at(k, "picks.start"), Some((GroupId::Geometry, "Start")), "no Entry and exit group: the start sits on Geometry");
}

// The 3D Pocket and the marking kinds (flow slice 18b; the 400-line law).
#[path = "table_tests_marks.rs"]
mod marks;

// The last milling kinds (flow slice 18c).
#[path = "table_tests_rest.rs"]
mod rest;
