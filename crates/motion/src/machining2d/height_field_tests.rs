//! #6442: the height-order refusals name the Heights group to correct
//! (Clearance Z, Retract Z). Each pin reads the field through `validate`
//! and checks that the sentence is the one that the generator always gave.

use super::*;
use crate::load::DEFAULT_OPTIMAL_LOAD;

fn contour() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        retract_z: 15.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: crate::entry::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: crate::path_picks::PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn pocket() -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 6.0,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: 40.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: 5.0,
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: crate::entry::Entry3D::Helix,
        helix_radius: 2.0,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links: crate::links::Links::PLANAR,
    }
}

fn chamfer() -> ChamferParams {
    ChamferParams {
        width: 2.0,
        angle_deg: 45.0,
        minimum_cone_radius: 0.0,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 20.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        inside: false,
    }
}

#[test]
fn the_good_params_pass() {
    assert!(contour().validate().is_ok() && pocket().validate().is_ok() && chamfer().validate().is_ok());
}

#[test]
fn a_clearance_below_the_top_names_clearance_z() {
    let mut c = contour();
    c.clearance_z = 5.0;
    let mut p = pocket();
    p.clearance_z = 5.0;
    let mut h = chamfer();
    h.clearance_z = 15.0;
    for e in [c.validate().unwrap_err(), p.validate().unwrap_err(), h.validate().unwrap_err()] {
        assert_eq!(e.field(), Some("Clearance Z"), "{e}");
    }
    assert_eq!(
        contour_msg(&c),
        "invalid machining parameters: clearance plane below the first cut level",
        "the sentence is unchanged"
    );
}

#[test]
fn a_retract_inside_the_material_names_retract_z() {
    let mut c = contour();
    c.retract_z = 5.0;
    let mut p = pocket();
    p.retract_z = Some(5.0);
    let mut h = chamfer();
    h.retract_z = Some(15.0);
    for e in [c.validate().unwrap_err(), p.validate().unwrap_err(), h.validate().unwrap_err()] {
        assert_eq!(e.field(), Some("Retract Z"), "{e}");
        assert!(e.to_string().ends_with("retract plane sits inside the material"));
    }
}

/// A cut whose top is below its floor names Bottom Z.
#[test]
fn a_top_below_the_floor_names_bottom_z() {
    let mut c = contour();
    c.top_z = -1.0;
    let mut p = pocket();
    p.top_z = 1.0;
    for e in [c.validate().unwrap_err(), p.validate().unwrap_err()] {
        assert_eq!(e.field(), Some("Bottom Z"), "{e}");
        assert!(e.to_string().ends_with("cut top below cut bottom"));
    }
}

/// A refusal about another value keeps no field: the action must not
/// open the Heights tab for a feed.
#[test]
fn another_refusal_names_no_field() {
    let mut c = contour();
    c.feed = 0.0;
    assert_eq!(c.validate().unwrap_err().field(), None);
}

fn contour_msg(c: &ContourParams) -> String {
    c.validate().unwrap_err().to_string()
}
