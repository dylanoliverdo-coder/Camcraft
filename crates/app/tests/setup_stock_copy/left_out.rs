//! #9143: three more jobs with an operation that the simulation leaves out. A
//! tilted operation behind a suppressed cut, a left-out setup on another
//! machine, and a first setup with only a probe before a carry that is refused.
//! Gate map: covers app::rest (across, steps, ahead), app::active_program.
//! Provenance: our own blocks, our own numbers.

use super::*;

use camcraft_app::active_program::suppressed_dependencies;
use camcraft_app::commands::{EditOperationParams, GenerateOperation, SetSetupMachine};
use camcraft_app::operation::Tilt;
use camcraft_app::rest;
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;

// #9181: the other machine cuts nothing, or cuts with a tool that the sim leaves out.
#[path = "left_out_machine.rs"]
mod other_machine;

/// Setup1 with a block of 20, a part, a face mill and a probe.
fn start() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    for name in [TOOL, "PRB-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    set_stock(&world, &mut h, "Setup1", square(20.0), 0.0);
    (world, h)
}

fn next(world: &World, h: &mut History, from: &str) {
    h.execute(world, CreateSetup::new(world, None, Some(from)).expect("the next setup"));
}

fn turn(world: &World, h: &mut History, setup: &str, z: f64) {
    h.execute(world, AlignPartToSetup::angles(world, setup, [0.0, 0.0, z]).expect("turn"));
}

fn generate(world: &World, h: &mut History, name: &str) -> Result<(), String> {
    h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    Ok(())
}

fn suppress(world: &World, h: &mut History, name: &str) {
    h.execute(world, EditOperationParams::with_suppressed(world, name, true).expect("suppress"));
}

/// A Face named `Last` in `setup`, with a tilt of zero degrees.
fn tilted_last(world: &World, h: &mut History, setup: &str, cut: f64, clearance: f64) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    let mut params = face(cut);
    if let OpParams::Face { clearance_z, tilt, .. } = &mut params {
        *clearance_z = Height::fixed(clearance);
        *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    h.execute(world, CreateOperation::new(world, "Last", TOOL, SrcRef::Stock, params).expect("create"));
}

/// `Middle` is on the old copy of 20 in Setup2 and has a path on record. Setup3
/// takes what Setup2 leaves, so the tilted `Last` is judged on the 20, and 39.5
/// stand. The post was silent before.
#[test]
fn a_tilted_operation_behind_a_suppressed_cut_is_held() {
    let (world, mut h) = start();
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup2");
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("carry"));
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 19.5, 80.0);
    tilted_last(&world, &mut h, "Setup3", 19.0, 24.0);
    generate(&world, &mut h, "Face1").expect("Face1");
    generate(&world, &mut h, "Middle").expect("Middle");
    suppress(&world, &mut h, "Middle");
    generate(&world, &mut h, "Last").expect("Last");
    let why = posting::post_setup_unwritten(&world).expect_err("Last counts on the cut of Middle");
    assert!(why.contains("Last was generated against the cut of suppressed Middle"), "{why}");
}

/// The control: a tilted operation does not read the cuts of its own setup, so
/// a suppressed one there does not hold it, also where the stock is carried in.
#[test]
fn a_tilted_operation_is_not_held_for_a_suppressed_cut_of_its_own_setup() {
    let (world, mut h) = start();
    next(&world, &mut h, "Setup1");
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    face_from(&world, &mut h, "Setup1", "Face1", 19.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 19.0, 80.0);
    tilted_last(&world, &mut h, "Setup2", 18.5, 80.0);
    for name in ["Face1", "Middle", "Last"] {
        generate(&world, &mut h, name).expect(name);
    }
    suppress(&world, &mut h, "Middle");
    assert!(rest::crosses_setup(&world, "Last", Some("Setup2")), "the stock is carried in");
    assert_eq!(suppressed_dependencies(&world), Vec::new());
    suppress(&world, &mut h, "Face1");
    let gone: Vec<String> = suppressed_dependencies(&world).into_iter().map(|d| d.gone).collect();
    assert_eq!(gone, ["Face1"], "the cut that is carried in is named");
}

/// Setup2 is on another machine and holds only a suppressed Face; `with_path`
/// says if it was generated. Setup4 is turned to `hold` degrees and takes the
/// block of Setup1, 40 faced to 39.5.
fn machine_between(with_path: bool, hold: f64, last: f64, clearance: f64) -> (World, Result<(), String>) {
    let (world, mut h) = start();
    for (from, setup, z) in [("Setup1", "Setup2", 90.0), ("Setup2", "Setup3", 90.0), ("Setup3", "Setup4", hold)] {
        next(&world, &mut h, from);
        if AlignPartToSetup::angles(&world, setup, [0.0, 0.0, z]).is_ok() {
            turn(&world, &mut h, setup, z);
        }
    }
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 39.0, 80.0);
    face_from(&world, &mut h, "Setup4", "Last", last, clearance);
    generate(&world, &mut h, "Face1").expect("Face1");
    if with_path {
        generate(&world, &mut h, "Middle").expect("Middle");
    }
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"));
    suppress(&world, &mut h, "Middle");
    let made = generate(&world, &mut h, "Last");
    (world, made)
}

/// The setup that the block `Last` meets in `setup` comes from, and its top.
fn block_of_last(world: &World, setup: &str) -> (String, f64) {
    let (origin, block) = rest::carried_stock_block(world, "Last", Some(setup)).expect("a carry").expect("a block");
    let (body, _) = rest::carried_stock_body(world, "Last", Some(setup), 25.0, block, camcraft_app::stock_sim::TiltRead::Covering).expect("a body").expect("material");
    (origin, body.1.z)
}

/// #9181: a suppressed cut with a path on record still refuses the carry out of
/// the other machine. Without a path the setup cuts nothing: `Last` is judged on
/// the block of Setup1, and only the program that is right for it posts.
#[test]
fn a_left_out_setup_on_another_machine_refuses_the_carry_only_with_a_path() {
    for (last, clearance, posts) in [(38.5, 80.0, true), (19.0, 24.0, false)] {
        let why = machine_between(true, 180.0, last, clearance).1.expect_err("the carry is refused");
        let named = why.contains(rest::REST_CARRY_REFUSAL) && why.contains(CARRY_MACHINE_CHANGE_REFUSAL) && why.contains("'Setup2'");
        assert!(named, "Last to Z {last}: {why}");

        let (world, made) = machine_between(false, 180.0, last, clearance);
        made.expect("Last is generated");
        let (origin, top) = block_of_last(&world, "Setup4");
        assert!(origin == "Setup1" && (top - 39.5).abs() < 1e-6, "the block that Last meets: {origin}, {top}");
        match posting::post_setup_unwritten(&world) {
            Ok(_) => assert!(posts, "Last to Z {last} posted"),
            Err(why) => assert!(!posts && !why.contains(CARRY_MACHINE_CHANGE_REFUSAL), "Last to Z {last}: {why}"),
        }
    }
}

/// With the hold of Setup2, Setup4 is an old copy itself: the stock is not
/// carried out of Setup2, so its machine refuses nothing. `Last` is judged on
/// the real block, and the check of the old copies holds the post.
#[test]
fn an_old_copy_in_the_hold_of_a_left_out_setup_on_another_machine_is_held() {
    for with_path in [false, true] {
        for (last, clearance) in [(38.5, 80.0), (19.0, 24.0)] {
            let (world, made) = machine_between(with_path, 90.0, last, clearance);
            made.expect("Last is generated");
            assert!(setup_stock::same_hold(&world, "Setup2", "Setup4"));
            let (origin, block) = rest::carried_stock_block(&world, "Last", Some("Setup4")).expect("a carry").expect("a block");
            assert_eq!(origin, "Setup1");
            let (body, _) = rest::carried_stock_body(&world, "Last", Some("Setup4"), 25.0, block, camcraft_app::stock_sim::TiltRead::Covering).expect("a body").expect("material");
            assert!((body.1.z - 39.5).abs() < 1e-6, "the block that Last meets: {}", body.1.z);
            posting::post_setup_unwritten(&world).expect_err("an old copy does not post");
        }
    }
}

/// Setup1 cuts nothing and Setup2 cannot take its stock. The generation says
/// why, with the names of the two setups.
#[test]
fn a_refused_carry_after_a_first_setup_that_cuts_nothing_says_why() {
    for probe in [true, false] {
        let (world, mut h) = start();
        next(&world, &mut h, "Setup1");
        turn(&world, &mut h, "Setup2", 90.0);
        if probe {
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("probe"));
        }
        h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        let last = CreateOperation::new(&world, "Last", TOOL, SrcRef::Entity("part".into()), face(5.0)).expect("create");
        h.execute(&world, last);
        let why = generate(&world, &mut h, "Last").expect_err("the carry is refused");
        let named = why.contains(rest::REST_CARRY_REFUSAL) && why.contains("'Setup1'") && why.contains("'Setup2'");
        assert!(named, "probe {probe}: {why}");
    }
}
