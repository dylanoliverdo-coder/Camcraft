//! #7409: the radial stock to leave of Rotary Parallel, Rotary Flow and
//! Rotary Guided in the file. The key is additive: an op without an
//! allowance writes no key (every older file opens and saves byte for
//! byte as before), a stated value rides the file and reads back, and a
//! negative value in a file is refused by name at the loader.
//! Provenance: our own fixtures.

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{cube, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{seed_params, OpParams, OpType, SrcRef};
use camcraft_app::project::{self, ProjectError};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const KINDS: [(&str, OpType); 3] = [("RP", OpType::RotaryParallel), ("RF", OpType::RotaryFlow), ("RG", OpType::RotaryGuided)];

fn with(kind: OpType, s: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    match &mut p {
        OpParams::RotaryParallel { stock_to_leave, .. }
        | OpParams::RotaryFlow { stock_to_leave, .. }
        | OpParams::RotaryGuided { stock_to_leave, .. } => *stock_to_leave = s,
        _ => unreachable!("a rotary ball kind"),
    }
    p
}

fn doc(s: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let part = cube(Point3::new(-20.0, -5.0, -5.0), Point3::new(20.0, 5.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part.facets.to_vec())));
    for (name, kind) in KINDS {
        let op = CreateOperation::new(&world, name, "BN-0600", SrcRef::Entity("part".into()), with(kind, s));
        h.execute(&world, op.expect("create"));
    }
    world
}

fn leave_of(world: &World, name: &str) -> f64 {
    let e = model::find_by_name(world, name).expect("op");
    match model::operation_of(world, &e).expect("operation").params {
        OpParams::RotaryParallel { stock_to_leave, .. }
        | OpParams::RotaryFlow { stock_to_leave, .. }
        | OpParams::RotaryGuided { stock_to_leave, .. } => stock_to_leave,
        other => panic!("{name}: a rotary ball kind, got {other:?}"),
    }
}

#[test]
fn no_allowance_writes_no_key_and_a_stated_one_reads_back() {
    let bare = project::save_text(&doc(0.0)).expect("save");
    assert!(!bare.contains("\"stock_to_leave\""), "0 writes no key: {bare}");
    let w = new_world();
    project::open(&w, &bare).expect("open");
    assert_eq!(project::save_text(&w).expect("resave"), bare, "byte for byte");
    let set = project::save_text(&doc(0.35)).expect("save");
    assert_eq!(set.matches("\"stock_to_leave\": 0.35").count(), 3, "{set}");
    let w = new_world();
    project::open(&w, &set).expect("open");
    for (name, _) in KINDS {
        assert_eq!(leave_of(&w, name), 0.35, "{name}");
    }
    assert_eq!(project::save_text(&w).expect("resave"), set, "byte for byte");
    // Each op writes one key (three, above), so each kind's own key is
    // negated in turn: the loader refuses a negative allowance on Rotary
    // Parallel, Rotary Flow and Rotary Guided alike.
    let key = "\"stock_to_leave\": 0.35";
    for (n, (i, _)) in set.match_indices(key).enumerate() {
        let bad = format!("{}\"stock_to_leave\": -0.35{}", &set[..i], &set[i + key.len()..]);
        assert!(matches!(project::open(&new_world(), &bad), Err(ProjectError::Corrupt(_))), "key {n}: a negative allowance must not load");
    }
}
