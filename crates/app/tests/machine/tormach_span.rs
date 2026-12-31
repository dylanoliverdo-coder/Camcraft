//! #7250: the Tormach 1100MX X slide is 18 in long. A face in one set-up
//! from about X-15 to X+15 in has each position inside the file's `-18..18`
//! band, but it spans 30 in, so the document check refuses it by name and
//! the post is blocked. The same face that spans 18 in or less passes, and
//! the check names the preset check that remains.
//!
//! Gate map: covers app::machine (check_ops), post::machine (span).
//! Provenance: our own reading of slide geometry; the travel that the
//! Tormach 1100MX operator's manual publishes, as stated in
//! `assets/machines/tormach-1100mx.mch`.

use camcraft_app::{
    commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock},
    geometry::{IDENTITY_Q, Point3, cube},
    machine::{self, MachineCheck, check_document},
    operation::{Height, OpParams, SrcRef},
    posting,
    schema::Location,
    stock::StockShape,
    tools::catalog,
    world::new_world,
};
use flecs_ecs::prelude::World;

const NAME: &str = "Tormach 1100MX";
const TOOL: &str = "EM-0400-2FL";
const INCH: f64 = 25.4;

/// A face over a plate `width` mm in X, centred on the work origin, on the
/// built-in 1100MX.
fn face_on_the_1100mx(width: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, NAME).expect("the built-in 1100MX"));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: IDENTITY_Q };
    let stock = StockShape::Box { dx: width + 20.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, loc).expect("stock"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    // The 1100MX spindle turns 10000 rpm at most; the catalog tool asks more.
    tool.rpm = 8000.0;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let half = width * 0.5;
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-half, -30.0, 0.0), Point3::new(half, 30.0, 18.0))));
    let op = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None,
        stepover: 3.0, clearance_z: Height::fixed(25.0), cut_z: Height::fixed(18.0),
        top_z: None, stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, op).expect("create face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate face"));
    world
}

fn checked(world: &World) -> MachineCheck {
    let (_, m) = machine::of(world);
    check_document(world, &m.expect("the 1100MX is mounted")).expect("checks")
}

#[test]
fn the_1100mx_states_the_length_of_each_slide() {
    let world = new_world();
    History::default().execute(&world, LoadMachine::builtin(&world, NAME).expect("the built-in 1100MX"));
    let (_, m) = machine::of(&world);
    let m = m.expect("mounted");
    let stroke = |n: &str| m.axes.iter().find(|a| a.name == n).and_then(|a| a.stroke);
    for (axis, inches) in [("X", 18.0), ("Y", 11.0), ("Z", 16.25)] {
        let got = stroke(axis);
        assert!(
            got.is_some_and(|mm| (mm - inches * INCH).abs() < 1e-6),
            "{axis}: stroke {got:?}, want {inches} in"
        );
    }
}

#[test]
fn a_face_from_x_minus_15_to_x_plus_15_in_is_refused_and_never_posts() {
    // 30 in: each position is inside -18..18 in, but the slide is 18 in.
    let world = face_on_the_1100mx(30.0 * INCH - 20.0);
    let c = checked(&world);
    assert!(
        c.problems.iter().any(|p| p.contains("the program spans") && p.contains(" in X") && p.contains("the slide is 457.200 mm long")),
        "{:?}",
        c.problems
    );
    assert!(!c.problems.iter().any(|p| p.contains("the stroke is")), "no position is outside the band: {:?}", c.problems);
    let report = posting::verification_report(&world);
    assert!(report.problems.iter().any(|p| p.contains("the slide is")), "the span blocks the post: {:?}", report.problems);
    let path = std::env::temp_dir().join(format!("camcraft_tormach_span_{}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &path);
    let _ = std::fs::remove_file(&path);
    assert!(posted.is_err(), "a span past the slide never posts");
}

#[test]
fn the_same_face_that_spans_18_in_or_less_passes_and_names_the_preset_check() {
    // 16 in of plate: the path, with its tool and run-out, spans less than 18 in.
    let world = face_on_the_1100mx(16.0 * INCH);
    let c = checked(&world);
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    assert!(c.notes.iter().any(|n| n.contains(" X spans ") && n.contains("457.200 mm slide") && n.contains("preset")), "{:?}", c.notes);
}
