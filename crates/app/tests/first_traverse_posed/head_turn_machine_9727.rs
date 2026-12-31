//! #9727: what the machine, the post and the heights tell the law of the first rapids on a
//! head that tilts: the spindle housing, the order that a script of the user declares, and
//! the clearance number of a height that is not fixed.
//!
//! Provenance: the reviews of #9905, our own synthetic block; no vendor material.
//!
//! Gate map (#9727): covers app::operation (first_traverse_head, first_traverse_live,
//! first_traverse_posed).

use camcraft_app::commands::{EditOperationParams, GenerateOperation, History, LoadMachine, SelectPost};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, HeightReference, OpParams};
use camcraft_app::schema::PostRef;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::head_turn_9727::{JOB, Job, held_in, world_of};

/// The turns of `job` that are held with a spindle housing of `(diameter, length)`:
/// true for one that is held for a fixture.
fn turns_held(job: &Job<'_>, housing: Option<(f64, f64)>) -> Vec<bool> {
    let world = world_of(job);
    let mut head = camcraft_app::machine::of_setup(&world, None).1.expect("machine");
    (head.spindle_d, head.spindle_len) = housing.unzip();
    History::default().execute(&world, LoadMachine::new(&world, "head.mch".into(), Some(head)).expect("machine"));
    held_in(&world).iter().filter_map(|w| if let Warning::HeadTurnHit { fixture, .. } = w { Some(*fixture) } else { None }).collect()
}

/// The tool ends 120 mm over its tip, at Y-155 on the plane of the front face. A clamp from
/// Y-180 to Y-170 is under the clearance height, and only the housing gets to it.
#[test]
fn the_spindle_housing_is_swept_on_the_turn() {
    let clamp = Some((Point3::new(-10.0, -180.0, 0.0), Point3::new(10.0, -170.0, 50.0)));
    let job = Job { origin: 40.0, clearance: 55.0, clamp, ..JOB };
    assert!(turns_held(&job, None).is_empty(), "no housing");
    assert_eq!(turns_held(&job, Some((100.0, 100.0))), [true]);
}

/// Where the turn also crosses X and Y, the low side of a wide housing is the lowest point:
/// 120 mm up the tool at 30 degrees, less the half of 500 mm across.
#[test]
fn the_low_side_of_the_spindle_housing_counts_where_x_and_y_are_not_known() {
    let job = Job { origin: 40.0, clearance: 43.0, tilt: (30.0, 0.0), at: Some((0.0, -20.0)), slot: Some((0.0, 10.0)), ..JOB };
    assert!(turns_held(&job, None).is_empty(), "no housing");
    assert_eq!(turns_held(&job, Some((500.0, 100.0))), [false]);
}

/// No shipped post that posts on this machine turns the head first. A script of the user
/// that declares it is taken at its word, and the same script without the word is read.
#[test]
fn a_script_that_declares_the_turn_first_is_not_read_by_this_law() {
    let text = posting::builtin_post_text("Fanuc").expect("fanuc.cps");
    let dir = std::env::temp_dir().join(format!("camcraft_9727_order_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let world = world_of(&Job { origin: 40.0, clearance: 43.0, ..JOB });
    let held = [("plain.cps", text.to_string()), ("declared.cps", format!("{text}\nrotariesBeforeTraverse = true;\n"))].map(|(name, script)| {
        let file = dir.join(name);
        std::fs::write(&file, script).expect("write the script");
        let post = PostRef::File(file.to_string_lossy().into_owned());
        History::default().execute(&world, SelectPost::new(&world, post).expect("post"));
        held_in(&world).iter().any(|w| matches!(w, Warning::HeadTurnHit { .. }))
    });
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(held, [true, false], "plain, declared");
}

/// `job` with its clearance as a height over the top of the stock. The post writes that
/// height in the Z of the setup. Along the tilted tool, the top is a different number.
fn over_the_stock(job: &Job<'_>, offset: f64) -> World {
    let world = world_of(job);
    let op = model::find_by_name(&world, "P").expect("op");
    let mut params = model::operation_of(&world, &op).expect("operation").params;
    let OpParams::Slot { clearance_z, .. } = &mut params else { panic!("a slot") };
    *clearance_z = Height { reference: HeightReference::TopOfStock, offset };
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "P", params).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "P").expect("generate"));
    world
}

/// On the right face, the top is at Z40 in the setup and at 20 along the tool: 15 mm over it
/// is Z55 in the program and 35 along the tool. The read at 35 held this clear job (a
/// review of #9905).
#[test]
fn a_height_over_the_stock_is_read_at_the_z_that_the_post_writes() {
    let world = over_the_stock(&Job { tilt: (0.0, 90.0), ..JOB }, 15.0);
    let held = held_in(&world);
    assert!(held.is_empty(), "{held:?}");
    let program = posting::post_setup_unwritten(&world).expect("the program posts").program;
    let up = program.lines().find(|l| l.contains("G43") && l.contains('Z')).expect("the first Z");
    assert!(up.contains("Z55."), "{up}");
}

/// The other direction. The origin of the plane is 30 mm behind the face, so the top is at
/// 65 along the tool: 5 mm over it is Z45 in the program and 70 along the tool. A clamp to
/// Z50 is in the way of the upright tool, and the read at 70 went over it.
#[test]
fn a_clamp_over_the_z_that_the_post_writes_is_held() {
    let clamp = Some((Point3::new(100.0, 100.0, 0.0), Point3::new(110.0, 110.0, 50.0)));
    let world = over_the_stock(&Job { tilt: (0.0, 90.0), at: Some((0.0, 0.0)), origin: 35.0, clamp, ..JOB }, 5.0);
    let held = held_in(&world);
    let low = |w: &Warning| matches!(w, Warning::FirstTraverseLow { height_mm: 45.0, top_mm: 50.0, fixture: true, tilted: false, .. });
    assert!(held.iter().any(low), "{held:?}");
    posting::post_setup_unwritten(&world).expect_err("the program must not post");
}
