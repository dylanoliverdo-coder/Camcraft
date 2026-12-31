//! A thread below a counterbore step (#6125): the narrow bore's top read
//! from the model (`machining2d::resolve_thread_steps`) at each of its
//! boundaries - no step, one pitch of bore, the major circle plus the
//! wall sag, the record's mouth, two steps, cones and chamfers at the
//! step - and the kept-path re-judge granting the same narrow bore that
//! generation granted.
//!
//! Provenance: ISO 724 (M8 x 1.25: minor Ø6.647, major Ø8); our own
//! fixtures.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

use crate::thread_support::*;

const R: f64 = R_M8;

/// A Ø13 x 5 counterbore whose floor stands at `floor`, over the minor bore.
fn counterbore(radius: f64, floor: f64) -> [(f64, f64); 4] {
    [(radius, TOP), (radius, floor), (R, floor), (R, DRILL_FLOOR)]
}

fn refusal(made: Result<camcraft_app::cl::Toolpath, String>) -> String {
    made.err().unwrap_or_default()
}

#[test]
fn a_stepped_record_whose_bore_runs_to_the_mouth_threads_from_the_mouth() {
    // The record says stepped, the model has no step: the narrow wall
    // reaches the mouth, so the thread keeps its start and generates clean.
    let (world, made) = thread_on(disc_with_hole(R), stepped_hole(TOP));
    made.expect("no step in the model: threaded as drawn");
    assert_clean(&world);
}

#[test]
fn one_pitch_of_bore_under_the_step_is_the_least_that_threads() {
    // Floor z 8, pitch 1.25: a step floor at 9.25 leaves exactly one pitch.
    for (step, ok) in [(9.2, false), (9.25, true), (9.3, true), (FLOOR, false)] {
        let msg = refusal(stepped_thread(&counterbore(6.5, step)).1);
        if ok {
            assert!(!msg.contains("reaches into the step"), "step floor {step}: {msg}");
        } else {
            assert!(msg.contains("reaches into the step") && msg.contains(&format!("ends at z {step:.3}")), "step floor {step}: {msg}");
        }
    }
}

#[test]
fn a_step_is_refused_inside_the_major_plus_the_wall_sag_only() {
    // M8's major radius 4.000 plus WALL_SAG 0.05: 4.050.
    let inside = refusal(stepped_thread(&counterbore(4.04, 15.0)).1);
    assert!(inside.contains("stands inside the thread's 8.000 mm major diameter"), "{inside}");
    let outside = refusal(stepped_thread(&counterbore(4.06, 15.0)).1);
    assert!(!outside.contains("stands inside"), "{outside}");
}

#[test]
fn model_above_the_records_mouth_is_not_the_step() {
    // A Ø7.6 lip from z 18 to the top stands inside the major, but above
    // the record's mouth at z 17: only the span up to the mouth is read.
    let mesh = disc_with_profile(&[(3.8, TOP), (3.8, 18.0), (6.5, 18.0), (6.5, 15.0), (R, 15.0), (R, DRILL_FLOOR)]);
    let msg = refusal(thread_on(mesh, stepped_hole(17.0)).1);
    assert!(!msg.contains("stands inside"), "{msg}");
}

#[test]
fn two_steps_start_the_thread_at_the_lowest_step_floor() {
    let profile = [(6.5, TOP), (6.5, 15.0), (5.0, 15.0), (5.0, 12.0), (R, 12.0), (R, DRILL_FLOOR)];
    let (world, made) = stepped_thread(&profile);
    let path = made.expect("threaded under both steps");
    assert_clean(&world);
    let top = path.moves.iter().filter(|m| m.arc.is_some()).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    assert!(top <= 12.0 + 1e-6, "the helix stays in the narrow bore: {top}");
}

#[test]
fn a_cone_or_chamfer_at_the_step_is_refused_by_name() {
    // Under a counterbore, a 0.5 mm 45-degree chamfer, a 60-degree and a
    // 120-degree countersink at the narrow bore's mouth: each cone passes
    // inside the major circle just above the bore's top, where the
    // helix's run-out puts teeth. Their corners stand outside it or on
    // the bore's top, so the cone is read by facet.
    let rise = |half_deg: f64, dr: f64| dr / half_deg.to_radians().tan();
    for (name, dr, half) in [("45-degree chamfer", 0.5, 45.0), ("60-degree", 0.8, 30.0), ("120-degree", 1.5, 60.0)] {
        let foot = 15.0 - rise(half, dr);
        let mesh = disc_with_profile(&[(6.5, TOP), (6.5, 15.0), (R + dr, 15.0), (R, foot), (R, DRILL_FLOOR)]);
        let msg = refusal(thread_on(mesh, stepped_hole(TOP)).1);
        assert!(msg.contains("stands inside the thread's 8.000 mm major diameter"), "{name}: {msg}");
    }
}

#[test]
fn a_120_degree_countersink_alone_threads_clean() {
    // No counterbore: recognition reads the cone as a cap and the hole
    // from its foot (a 60-degree cone is not recognised at all: #6163).
    let dr: f64 = 5.0 - R;
    let foot = TOP - dr / 60f64.to_radians().tan();
    let (world, made) = stepped_thread(&[(5.0, TOP), (R, foot), (R, DRILL_FLOOR)]);
    made.expect("threaded under the countersink");
    assert_clean(&world);
}

/// A stock-source thread (Law::Hole: the kept-path re-judge reads its
/// grant) in the counterbored disc, the stock made from the disc and a
/// stock-source tap drill ahead: the world and the generated Thread1.
fn kept_world() -> (flecs_ecs::prelude::World, History, camcraft_app::schema::Operation, camcraft_app::cl::Toolpath) {
    let mesh = disc_with_profile(&counterbore(6.5, 15.0));
    let rec = camcraft_app::drilling::recognize(&mesh.facets).first().cloned().expect("recognised");
    assert!(rec.stepped, "the counterbore folds into one stepped record");
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, MULTI, catalog_tool(MULTI)).expect("mill"));
    h.execute(&world, AddTool::new(&world, DRILL, tap_drill(tap_drill_for(R))).expect("drill"));
    h.execute(&world, ImportModel::from_mesh("disc", mesh));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "disc".into() }, Location::default());
    h.execute(&world, stock.expect("stock from the disc"));
    let ahead = drill(tap_drill_for(R) * 0.5, DRILL_FLOOR);
    h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, ahead).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    let mut params = thread(R, None, camcraft_app::cl::ThreadHand::Right, true);
    if let OpParams::Thread { holes, .. } = &mut params {
        *holes = vec![Hole { floor_z: FLOOR, ..rec }];
    }
    h.execute(&world, CreateOperation::new(&world, "Thread1", MULTI, SrcRef::Stock, params).expect("thread op"));
    h.execute(&world, GenerateOperation::new(&world, "Thread1").expect("the stock-source thread under the step generates"));
    let e = model::find_by_name(&world, "Thread1").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let path = model::toolpath_of(&world, &e).expect("cached path").path;
    (world, h, op, path)
}

#[test]
fn the_kept_path_re_judge_grants_the_same_narrow_bore_as_generation() {
    // Granted from the mouth (z 20), the step floor's ring would read as
    // a cut into the part; generation granted the bore from z 15.
    let (world, _h, op, path) = kept_world();
    assert_eq!(blocking(&world), Vec::<String>::new(), "generation's verdict");
    let problem = camcraft_app::operation::kept_rejudge::moved_part_problem(&world, "Thread1", &op, &path);
    assert_eq!(problem, None, "the re-judge agrees with generation");
}

#[test]
fn a_step_the_re_judge_cannot_read_grants_nothing() {
    // The stock replaced by a solid box: the narrow bore is gone from the
    // op's material, so the re-judge gives no thread grant, and the
    // teeth in the part's wall are a cut into the part - refused.
    let (world, mut h, op, path) = kept_world();
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    let problem = camcraft_app::operation::kept_rejudge::moved_part_problem(&world, "Thread1", &op, &path);
    assert!(problem.is_some(), "no grant: refused");
}
