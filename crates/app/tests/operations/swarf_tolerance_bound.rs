//! #4855: the swarf kinds' tolerance is the envelope's finish budget,
//! and with it the edge's allowance on a rapid out of a cut. It has a
//! stated upper bound, and a larger value is refused, by field and
//! value, when the operation is made or edited. A project saved with a
//! larger value (legal before the bound) still loads and saves byte for
//! byte; its operation refuses by name when it is generated.
//!
//! Provenance: our own fixture (a plain box part).
//!
//! Gate map: covers app::operation (OpParams::named_refusal, collect_job), app::commands (CreateOperation,
//! EditOperationParams, GenerateOperation), app::project (validate, open, save_text).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::project;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

/// The stated bound, mm (`operation::SWARF_TOLERANCE_MAX`).
const BOUND: f64 = 1.0;

fn swarf(tolerance: f64, ladder: bool) -> OpParams {
    let (clearance_z, top_z, bottom_z) = (Height::fixed(25.0), Height::fixed(10.0), Height::fixed(0.0));
    if ladder {
        OpParams::AdvancedSwarf {
            tolerance, chord_tolerance: None, stepover: Some(2.0), clearance_z, retract_z: None, top_z, bottom_z,
            feed: 500.0, plunge_feed: 100.0, climb: true, lead_deg: 15.0, lag_deg: 0.0, max_tilt_deg: 60.0,
            passes: 2, picks: Default::default(),
        }
    } else {
        OpParams::Swarf {
            tolerance, chord_tolerance: None, stepover: Some(2.0), clearance_z, retract_z: None, top_z, bottom_z,
            feed: 500.0, plunge_feed: 100.0, climb: true, lead_deg: 15.0, lag_deg: 0.0, max_tilt_deg: 60.0,
            picks: Default::default(),
        }
    }
}

fn world() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
    let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
    let at = Location { pos: Point3::new(-10.0, -10.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("catalog ball").1;
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    world
}

fn create(world: &World, name: &str, params: OpParams) -> Result<CreateOperation, CommandError> {
    CreateOperation::new(world, name, "BN-0600", SrcRef::Entity("part".into()), params)
}

#[test]
fn a_swarf_tolerance_above_the_bound_is_refused_when_the_op_is_made() {
    let world = world();
    for ladder in [false, true] {
        let tol = BOUND + 0.001;
        let Err(CommandError::Invalid(why)) = create(&world, "SW", swarf(tol, ladder)) else {
            panic!("ladder {ladder}: a tolerance of {tol} must be refused at creation");
        };
        assert!(why.contains("tolerance") && why.contains(&tol.to_string()), "ladder {ladder}: {why}");
        assert_eq!(swarf(tol, ladder).named_refusal().as_deref(), Some(why.as_str()), "ladder {ladder}");
    }
}

#[test]
fn a_swarf_tolerance_at_the_bound_is_made() {
    let world = world();
    for (i, ladder) in [false, true].into_iter().enumerate() {
        assert_eq!(swarf(BOUND, ladder).named_refusal(), None, "ladder {ladder}");
        assert!(create(&world, &format!("SW{i}"), swarf(BOUND, ladder)).is_ok(), "ladder {ladder}");
    }
}

#[test]
fn a_swarf_tolerance_above_the_bound_is_refused_when_the_op_is_edited() {
    let world = world();
    for (i, ladder) in [false, true].into_iter().enumerate() {
        let name = format!("SW{i}");
        History::default().execute(&world, create(&world, &name, swarf(0.1, ladder)).expect("made"));
        let Err(CommandError::Invalid(why)) = EditOperationParams::new(&world, &name, swarf(1.5, ladder)) else {
            panic!("ladder {ladder}: a tolerance of 1.5 must be refused on edit");
        };
        assert!(why.contains("tolerance must be at most 1 mm") && why.contains("(got 1.5)"), "ladder {ladder}: {why}");
        assert!(EditOperationParams::new(&world, &name, swarf(BOUND, ladder)).is_ok(), "ladder {ladder}: at the bound");
    }
}

#[test]
fn a_saved_project_past_the_bound_loads_saves_as_it_was_and_refuses_on_generate() {
    // A project saved before the bound, with a swarf tolerance of 1.5:
    // the load door stays open and the file is unchanged by a save.
    let world = world();
    for (i, ladder) in [false, true].into_iter().enumerate() {
        History::default().execute(&world, create(&world, &format!("SW{i}"), swarf(0.1, ladder)).expect("made"));
    }
    let made = project::save_text(&world).expect("save");
    assert_eq!(made.matches("\"tolerance\": 0.1,").count(), 2, "the two swarf tolerances: {made}");
    let old = made.replace("\"tolerance\": 0.1,", "\"tolerance\": 1.5,");
    let loaded = camcraft_app::world::new_world();
    project::open(&loaded, &old).expect("a saved swarf tolerance of 1.5 still loads");
    assert_eq!(project::save_text(&loaded).expect("resave"), old, "byte-identical round trip");
    for name in ["SW0", "SW1"] {
        let Err(CommandError::Machining(why)) = GenerateOperation::new(&loaded, name) else {
            panic!("{name}: a loaded tolerance of 1.5 must be refused on generate");
        };
        let said = format!("{name}: invalid machining parameters: tolerance must be at most 1 mm for a swarf operation (got 1.5)");
        assert_eq!(why, said);
    }
}
