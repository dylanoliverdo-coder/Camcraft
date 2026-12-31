//! The table of the operation page for the 3D Pocket and the marking kinds
//! (flow slice 18b): one control for each field of the draft.
//! Gate map: covers ui::egui_app::op_page (table, summary).
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::{OpParams, OpType, seed_params};

use super::super::super::{GroupId, SEC_LEADS, SEC_PASSES, page_of};
use super::super::each_field_has_a_control;
use super::at;

/// Flow slice 18b: the fields of a 3D Pocket, with no rest pattern.
#[test]
fn each_field_of_a_pocket3d_has_a_control() {
    let OpParams::Pocket3D {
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
        strategy: _,
        entry: _,
        helix_radius: _,
        links: _,
        rest_rough: _,
        optimal_load: _,
        feed_opt: _,
        method: _,
        shell: _,
        pass_start: _,
        picks: _,
    } = seed_params(OpType::Pocket3D.ordinal())
    else {
        panic!("the seed of a 3D Pocket is a 3D Pocket");
    };
    let names = [
        "stepover", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "climb", "strategy",
        "entry", "helix_radius", "links", "rest_rough", "optimal_load", "feed_opt", "method", "shell", "pass_start", "picks",
    ];
    each_field_has_a_control(OpType::Pocket3D, "pocket3d", &names);
    assert_eq!(at(OpType::Pocket3D, "picks.start"), Some((GroupId::Leads, "Start")));
}

/// Flow slice 18b: the fields of a 2D Chamfer; its depth follows from the
/// width and the angle, so it has no Passes.
#[test]
fn each_field_of_a_chamfer_has_a_control() {
    let OpParams::Chamfer2D {
        width: _,
        angle_deg: _,
        minimum_cone_radius: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        side: _,
        tolerance: _,
        tilt: _,
        picks: _,
    } = seed_params(OpType::Chamfer2D.ordinal())
    else {
        panic!("the seed of a 2D Chamfer is a 2D Chamfer");
    };
    let names = [
        "width", "angle_deg", "minimum_cone_radius", "clearance_z", "retract_z", "top_z", "feed", "plunge_feed", "climb", "side", "tolerance", "tilt",
        "picks",
    ];
    each_field_has_a_control(OpType::Chamfer2D, "chamfer2_d", &names);
    let page = page_of(OpType::Chamfer2D).expect("the 2D Chamfer page");
    assert!(page.group(SEC_PASSES).is_none() && page.group(SEC_LEADS).is_none());
}

/// Flow slice 18b: the fields of a Deburr, the file's flat break names
/// included.
#[test]
fn each_field_of_a_deburr_has_a_control() {
    let OpParams::Deburr {
        width: _,
        clearance_z: _,
        top_z: _,
        bottom_z: _,
        feed: _,
        plunge_feed: _,
        exclude_edges: _,
        min_edge_angle_deg: _,
        exclude_holes: _,
        hole_min_diameter: _,
        hole_max_diameter: _,
        unreachable: _,
        sizing: _,
        picks: _,
    } = seed_params(OpType::Deburr.ordinal())
    else {
        panic!("the seed of a Deburr is a Deburr");
    };
    let names = [
        "width", "clearance_z", "top_z", "bottom_z", "feed", "plunge_feed", "exclude_edges", "min_edge_angle_deg", "exclude_holes",
        "hole_min_diameter", "hole_max_diameter", "unreachable", "sizing", "picks",
    ];
    each_field_has_a_control(OpType::Deburr, "deburr", &names);
    assert_eq!(at(OpType::Deburr, "sizing.passes"), Some((GroupId::Geometry, "Number of passes")), "the break rides Geometry");
    assert_eq!(at(OpType::Deburr, "climb"), None, "the cone follows the edge either way");
}

/// Flow slice 18b: the fields of a Trace and of its Engrave twin.
#[test]
fn each_field_of_a_trace_and_an_engrave_has_a_control() {
    let OpParams::Trace {
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        tilt: _,
        picks: _,
        edge: _,
    } = seed_params(OpType::Trace.ordinal())
    else {
        panic!("the seed of a Trace is a Trace");
    };
    let names = ["clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "climb", "tilt", "picks", "edge"];
    each_field_has_a_control(OpType::Trace, "trace", &names);
    let OpParams::Engrave {
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        tilt: _,
        picks: _,
    } = seed_params(OpType::Engrave.ordinal())
    else {
        panic!("the seed of an Engrave is an Engrave");
    };
    each_field_has_a_control(OpType::Engrave, "engrave", &names[..10]);
    for kind in [OpType::Trace, OpType::Engrave] {
        assert_eq!(at(kind, "picks.equal_steps"), Some((GroupId::Heights, "Equal depth steps")), "{kind:?}: the levels are Heights rows");
        assert_eq!(at(kind, "picks.path.start"), Some((GroupId::Geometry, "Start")), "{kind:?}: no Entry and exit group");
    }
}

/// Flow slice 18b: the fields of a V-Carve.
#[test]
fn each_field_of_a_vcarve_has_a_control() {
    let OpParams::VCarve {
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        flat_clear: _,
        flat_stepover: _,
        tilt: _,
        picks: _,
    } = seed_params(OpType::VCarve.ordinal())
    else {
        panic!("the seed of a V-Carve is a V-Carve");
    };
    let names = ["clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "flat_clear", "flat_stepover", "tilt", "picks"];
    each_field_has_a_control(OpType::VCarve, "v_carve", &names);
    assert_eq!(at(OpType::VCarve, "flat_stepover"), Some((GroupId::Passes, "Floor stepover")));
}
