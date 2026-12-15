//! #3555: Detect holes on a mill reads radial holes in the setup's own
//! frame. A bar with one blind D6 radial hole is held turned in an
//! aligned setup three ways:
//! - turned so that the hole's mouth faces +Z: the hole is a Z hole of
//!   that setup, stored in the hole list, and nothing is skipped;
//! - turned so that the mouth faces -Z (the #3448 case): no Z hole, the
//!   radial hole is named, never stored;
//! - turned about Z only: still radial, named with its turned direction.
//!
//! Provenance: our own synthetic bar (the cross-drilling fixture) and
//! plain rigid-body math; no vendor material consulted.

use crate::punched_bar;

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, History, ImportModel};
use camcraft_app::drilling::CrossHole;
use camcraft_app::geometry::{Point3, transform_point};
use camcraft_app::machine::{self, Kind};
use camcraft_app::operation::{self, DetectedHoles, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::setup_align;
use camcraft_app::world::new_world;

/// The bar of radius 25 about Z with one blind D6 radial hole whose
/// mouth looks along +X.
fn bar() -> camcraft_app::geometry::Mesh {
    let hole = CrossHole {
        origin: Point3::new(25.0, 0.0, 0.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 3.0,
        entry_d: 0.0,
        floor_d: -8.0,
        through: false,
    };
    punched_bar::punched_bar(25.0, -40.0, 20.0, &[hole])
}

/// Where a turn sends the modelled +X (the mouth's outward direction).
fn mouth_after(turn: [f64; 3]) -> Point3 {
    let r = setup_align::rotation_from_angles(turn).expect("turn");
    transform_point(Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 0.0, 0.0), r)
}

/// The turn about Y that points the mouth up (`up`) or down.
fn turn_about_y(up: bool) -> [f64; 3] {
    let t = [0.0, 90.0, 0.0];
    let z = mouth_after(t).z;
    assert!((z.abs() - 1.0).abs() < 1e-9, "a quarter turn about Y stands +X on Z: {z}");
    if (z > 0.0) == up { t } else { [0.0, -90.0, 0.0] }
}

/// Detect holes for a Drill op on the bar in Setup1, held by `turn`.
fn detect(turn: [f64; 3]) -> Result<DetectedHoles, String> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", bar()));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", turn).expect("turn"));
    assert_eq!(machine::kind_of_setup(&world, Some("Setup1")), Kind::Mill, "the default machine is a mill");
    let p = seed_params(OpType::Drill as usize);
    operation::detect_holes(&world, "D", &p, Some("Setup1"), &SrcRef::Entity("part".into()))
}

#[test]
fn a_setup_that_faces_the_radial_hole_drills_it_along_z() {
    let got = detect(turn_about_y(true)).expect("the turned hole is a Z hole");
    let OpParams::Drill { holes, cross, .. } = &got.params else { panic!("a Drill op") };
    assert_eq!(holes.len(), 1, "the hole faces the spindle now: {holes:?}");
    assert!((holes[0].radius - 3.0).abs() < 0.05, "the D6 hole: {holes:?}");
    assert!(cross.is_empty(), "a mill stores no cross hole: {cross:?}");
    assert!(got.skipped.is_empty(), "nothing is skipped: {:?}", got.skipped);
}

#[test]
fn a_setup_that_turns_the_mouth_down_names_the_hole() {
    let err = detect(turn_about_y(false)).expect_err("no hole a mill drills along Z");
    assert!(err.contains("6.000 mm radial hole"), "{err}");
    assert!(err.contains("along (0.000, 0.000, 1.000)"), "the plunge reads in the setup frame: {err}");
    assert!(err.contains("drill it in a setup that faces it"), "{err}");
}

#[test]
fn a_setup_turned_about_z_names_the_hole_in_its_frame() {
    let err = detect([0.0, 0.0, 90.0]).expect_err("still radial");
    let d = mouth_after([0.0, 0.0, 90.0]);
    // The plunge runs against the mouth's outward direction.
    let along = format!("along ({:.3}, {:.3}, 0.000)", tidy(-d.x), tidy(-d.y));
    assert!(err.contains("6.000 mm radial hole") && err.contains(&along), "{along} in: {err}");
}

fn tidy(v: f64) -> f64 {
    if v.abs() < 5e-4 { 0.0 } else { v }
}
