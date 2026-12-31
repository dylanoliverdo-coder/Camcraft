//! #9143: a setup between that holds only operations which the simulation leaves
//! out (a probe, a suppressed Face) does not hide an old
//! copy. The checks of the last setup stand on the real block, as if that setup
//! had no operation.
//! Gate map: covers app::rest (across, steps, ahead), app::setup_stock_copy.
//! Provenance: our own blocks, our own numbers.

use super::*;

use camcraft_app::commands::{EditOperationParams, GenerateOperation};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::SlotUndercutOp;
use camcraft_app::tools::ToolKind;

/// What Setup3 holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Middle {
    Empty,
    Probe,
    /// Generated, then suppressed: it has a path on record.
    Suppressed,
    /// Suppressed before the first generation: it has no path.
    SuppressedNew,
    Face,
    /// A T-slot cutter: the simulation counts it, the rest gives it no credit.
    Undercut,
}

/// The five setups of the issue. Setup1 has a block of 20, later 40, faced to
/// Z39.5. Setup2 is an old copy of 20. Setup3 is turned 90 degrees about Z and
/// holds `middle`. Setup4 is as Setup2. Setup5 is held as Setup3, and `Last`
/// goes to Z `last` from `clearance`.
fn five(middle: Middle, last: f64, clearance: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    for name in [TOOL, "PRB-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    let tslot = camcraft_app::undercut::cutter(ToolKind::TSlot, 10.0, 6.0, 4.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "TS", tslot).expect("T-slot"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    set_stock(&world, &mut h, "Setup1", square(20.0), 0.0);
    let next = |h: &mut History, from: &str| h.execute(&world, CreateSetup::new(&world, None, Some(from)).expect("the next setup"));
    next(&mut h, "Setup1");
    next(&mut h, "Setup2");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 90.0]).expect("turn"));
    next(&mut h, "Setup2");
    next(&mut h, "Setup3");
    if !setup_stock::same_hold(&world, "Setup3", "Setup5") {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup5", [0.0, 0.0, 90.0]).expect("turn"));
    }
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    match middle {
        Middle::Empty => {}
        Middle::Probe => {
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("probe"));
        }
        Middle::Undercut => {
            h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
            let slot = OpParams::SlotUndercut(SlotUndercutOp {
                a: Point2::new(-30.0, 0.0),
                b: Point2::new(30.0, 0.0),
                bulge: 0.0,
                width: 40.0,
                run_in: 15.0,
                neck_slot: 35.0,
                clearance_z: Height::fixed(80.0),
                retract_z: Some(Height::fixed(75.0)),
                top_z: Height::fixed(39.5),
                bottom_z: Height::fixed(28.0),
                stepover: 3.0,
                feed: 120.0,
                plunge_feed: 60.0,
                climb: true,
                picks: Default::default(),
            });
            h.execute(&world, CreateOperation::new(&world, "Middle", "TS", SrcRef::Stock, slot).expect("create"));
        }
        _ => face_from(&world, &mut h, "Setup3", "Middle", 39.0, 80.0),
    }
    let suppress = |h: &mut History| {
        h.execute(&world, EditOperationParams::with_suppressed(&world, "Middle", true).expect("suppress"));
    };
    face_from(&world, &mut h, "Setup5", "Last", last, clearance);
    if middle == Middle::SuppressedNew {
        suppress(&mut h);
        generate_without_middle(&world, &mut h);
        return world;
    }
    h.execute(&world, RegenerateProgram::new(&world));
    if middle == Middle::Suppressed {
        assert!(path_len(&world, "Middle") > 0, "Middle has a path on record");
        suppress(&mut h);
        h.execute(&world, RegenerateProgram::new(&world));
    }
    world
}

/// "Generate program" makes a path for a suppressed operation too, so the two
/// operations of the program are generated one by one.
fn generate_without_middle(world: &World, h: &mut History) {
    for name in ["Face1", "Last"] {
        h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    }
    assert_eq!(path_len(world, "Middle"), 0, "Middle has no path");
}

fn path_len(world: &World, op: &str) -> usize {
    let e = camcraft_app::model::find_by_name(world, op).expect("the operation");
    camcraft_app::model::toolpath_of(world, &e).map_or(0, |t| t.path.moves.len())
}

/// The block that the checks of `Last` read is the one that the simulation has:
/// 39.5 mm high, not the old copy of 20.
#[test]
fn a_setup_that_cuts_nothing_does_not_hide_the_old_copy() {
    let empty = posting::post_setup_unwritten(&five(Middle::Empty, 19.0, 24.0)).expect_err("the control: no operation in Setup3");
    assert!(empty.contains("Last") && empty.contains("uncut stock"), "{empty}");
    let mut silent = Vec::new();
    for middle in [Middle::Probe, Middle::Suppressed, Middle::SuppressedNew] {
        let world = five(middle, 19.0, 24.0);
        let block = setup_stock::incoming(&world, "Setup5").expect("the incoming stock");
        assert!((block.max[2] - 39.5).abs() < 1e-6, "{middle:?}: {}", block.max[2]);
        match posting::post_setup_unwritten(&world) {
            Ok(_) => silent.push(middle),
            Err(why) => assert!(why.contains("Last") && why.contains("uncut stock"), "{middle:?}: {why}"),
        }
    }
    assert!(silent.is_empty(), "the holder is in 20.5 mm of stock, and these post: {silent:?}");
}

/// The stamp has the chain, so a path that was saved before #9143 reads Stale.
#[test]
fn the_chain_of_the_stamp_goes_past_a_setup_that_cuts_nothing() {
    for middle in [Middle::Probe, Middle::Suppressed, Middle::SuppressedNew] {
        let world = five(middle, 19.0, 24.0);
        assert!(camcraft_app::rest::crosses_setup(&world, "Last", Some("Setup5")), "{middle:?}: the chain ends in Setup5");
    }
}

/// The old copy is in the setup of the suppressed operation itself, and the
/// next setup takes the stock with a turn. No path is on record, so no hold of
/// #110 is there. The setup is not in the program, so its copy has no line.
#[test]
fn a_suppressed_operation_on_the_old_copy_itself_does_not_hide_it() {
    for (last, clearance, posts) in [(19.0, 24.0, false), (38.5, 80.0, true)] {
        let world = new_world();
        let mut h = History::default();
        let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 5.0));
        h.execute(&world, ImportModel::from_mesh("part", part));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        set_stock(&world, &mut h, "Setup1", square(20.0), 0.0);
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 90.0]).expect("turn"));
        set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
        face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
        face_from(&world, &mut h, "Setup2", "Middle", 39.0, 80.0);
        h.execute(&world, EditOperationParams::with_suppressed(&world, "Middle", true).expect("suppress"));
        face_from(&world, &mut h, "Setup3", "Last", last, clearance);
        generate_without_middle(&world, &mut h);
        let posted = posting::post_setup_unwritten(&world);
        assert_eq!(posted.is_ok(), posts, "Last to Z {last}: {:?}", posted.err());
    }
}

/// The right program for the real block posts with each of them.
#[test]
fn the_right_program_for_the_real_block_posts() {
    for middle in [Middle::Empty, Middle::Probe, Middle::Suppressed, Middle::SuppressedNew] {
        let world = five(middle, 38.5, 80.0);
        assert!(held(&world).is_empty(), "{middle:?}: {:?}", held(&world));
        let posted = posting::post_setup_unwritten(&world);
        assert!(posted.is_ok(), "{middle:?}: {:?}", posted.err());
    }
}

/// An operation that the simulation counts is a stop in each reader: the last
/// setup is clipped to its old copy, and the copy holds the post.
#[test]
fn a_counted_operation_between_holds_the_old_copy() {
    for middle in [Middle::Face, Middle::Undercut] {
        let world = five(middle, 19.0, 24.0);
        let why = held(&world);
        assert_eq!(why.len(), 1, "{middle:?}: {why:?}");
        assert!(why[0].contains("setup 'Setup2'") && why[0].contains("20 mm in +Z"), "{middle:?}: {why:?}");
        assert!(posting::post_setup_unwritten(&world).is_err(), "{middle:?}: the post is held");
    }
}

/// The control for #110: where the chain reaches the cut of a suppressed
/// operation, the post is held for that cut by name, as before.
#[test]
fn a_suppressed_cut_that_the_chain_reaches_still_holds_the_post() {
    let world = five(Middle::Suppressed, 38.5, 80.0);
    let mut h = History::default();
    // Another hold than Setup3, so the stock is carried from Setup3 into Setup5.
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup5", [0.0, 0.0, 180.0]).expect("turn"));
    assert!(!setup_stock::same_hold(&world, "Setup3", "Setup5"));
    h.execute(&world, RegenerateProgram::new(&world));
    let why = posting::post_setup_unwritten(&world).expect_err("Last counts on the cut of Middle");
    assert!(why.contains("generated against the cut of suppressed Middle"), "{why}");
}

/// A project that is saved and opened again is refused too.
#[test]
fn a_saved_and_opened_project_is_refused_too() {
    let world = five(Middle::Probe, 19.0, 24.0);
    let saved = camcraft_app::project::save_text(&world).expect("save");
    let reopened = new_world();
    camcraft_app::project::open(&reopened, &saved).expect("open");
    assert!(posting::post_setup_unwritten(&reopened).is_err(), "the opened project posts");
}
