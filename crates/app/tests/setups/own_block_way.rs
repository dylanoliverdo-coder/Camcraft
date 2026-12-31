//! #9175: the stock beside a block, when more than two setups are on its way:
//! which block a setup stands on, and what an operation that the simulation
//! cannot read leaves. The rows of the two pre-reads of PR #9190.
//! Gate map: covers app::operation::standing_path and app::operation::standing_way.
//! Provenance: our own blocks, our own numbers.

use super::own_block_path::{OWN, TOOL, face, held, names_the_stock, post};
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, add_tool, at, catalog_tool, new_world};
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, ImportModel, LoadMachine, RegenerateProgram, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::Tilt;
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

const FULL: StockShape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 60.0 };

/// One setup of a job: the turn of the part, its own stock (`from_previous`: it
/// is there and not used), and its operations.
pub(super) struct Hold {
    pub(super) turn: [f64; 3],
    stock: StockShape,
    from_previous: bool,
    ops: Vec<(&'static str, OpParams)>,
}

pub(super) fn hold(stock: StockShape, ops: Vec<(&'static str, OpParams)>) -> Hold {
    Hold { turn: [0.0; 3], stock, from_previous: false, ops }
}

pub(super) fn carried(turn: [f64; 3], unused: StockShape, ops: Vec<(&'static str, OpParams)>) -> Hold {
    Hold { turn, stock: unused, from_previous: true, ops }
}

pub(super) fn job(holds: Vec<Hold>) -> World {
    job_with(holds, |_, _| {})
}

/// Its flute is longer than the stock is high: no shank and no holder meets it.
const LONG: &str = "EM-LONG";

/// `prepare` runs with a setup in each place, before its operations.
fn job_with(holds: Vec<Hold>, prepare: impl Fn(&World, &mut History)) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("casting", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 14.0))));
    add_tool(&world, &mut h, TOOL);
    let mut long = catalog_tool(TOOL);
    (long.flute_len, long.shank_len) = (70.0, long.shank_len + 60.0);
    h.execute(&world, AddTool::new(&world, LONG, long).expect("long tool"));
    for name in ["PRB-0400", "TN-1600-0R8"] {
        h.execute(&world, AddTool::new(&world, name, catalog_tool(name)).expect("tool"));
    }
    let names: Vec<String> = (1..=holds.len()).map(|i| format!("Setup{i}")).collect();
    for i in 0..holds.len() {
        let after = i.checked_sub(1).map(|p| names[p].as_str());
        h.execute(&world, CreateSetup::new(&world, None, after).expect("setup"));
    }
    for (hold, name) in holds.iter().zip(&names) {
        if hold.turn != [0.0; 3] {
            h.execute(&world, AlignPartToSetup::angles(&world, name, hold.turn).expect("turn"));
        }
        h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("active"));
        h.execute(&world, SetStock::new(&world, hold.stock.clone(), at(0.0, 0.0, 0.0)).expect("stock"));
    }
    for (hold, name) in holds.iter().zip(&names).skip(1) {
        let source = if hold.from_previous { StockSource::FromPrevious } else { StockSource::Own };
        if setup_stock::effective(&world, name) != Some(source) {
            h.execute(&world, SetSetupStockSource::new(&world, name, source).expect("source"));
        }
    }
    prepare(&world, &mut h);
    for (hold, name) in holds.into_iter().zip(&names) {
        h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("active"));
        for (op, params) in hold.ops {
            let tool = match params {
                OpParams::Probe { .. } => "PRB-0400",
                OpParams::Facing { .. } => "TN-1600-0R8",
                _ if op.starts_with("Long") => LONG,
                _ => TOOL,
            };
            h.execute(&world, CreateOperation::new(&world, op, tool, SrcRef::Stock, params).expect("operation"));
        }
    }
    h.execute(&world, RegenerateProgram::new(&world));
    world
}

pub(super) fn first() -> Hold {
    hold(FULL, vec![("Face1", face(25.0, 58.0, None))])
}

/// The Face of the issue: its rapids beside the block go to Z17.
fn low(name: &'static str) -> Vec<(&'static str, OpParams)> {
    vec![(name, face(45.0, 14.0, None))]
}

fn tilted() -> OpParams {
    let mut params = face(45.0, 57.0, None);
    if let OpParams::Face { tilt, clearance_z, .. } = &mut params {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0, 0.0, 58.0] });
        *clearance_z = Height::fixed(110.0);
    }
    params
}

/// The refusals of this clause. Another one of the same kind reads the declared
/// stock of the setup.
pub(super) fn beside(world: &World) -> Vec<String> {
    held(world).into_iter().filter(|p| p.contains("the setup before leaves standing to")).collect()
}

#[track_caller]
fn names(world: &World, op: &str, top: &str) {
    let held = beside(world);
    assert!(held.len() == 1 && held[0].contains(op) && held[0].contains(top), "{held:?}");
}

/// One touch, 5 mm under the edge at `target`.
fn probe(target: [f64; 3], dir: ProbeDir, approach: f64) -> OpParams {
    OpParams::Probe {
        clearance_z: Height::fixed(target[2] + 25.0), mode: ProbeMode::Edge, dir, dir_y: ProbeDir::YPos, target, radius: 10.0,
        size: [0.0, 0.0], approach, overtravel: 1.0, backoff: approach, fast_feed: 300.0, slow_feed: 30.0, depth: 5.0, inset: 5.0,
        set_wcs: None, tolerance: 0.5,
    }
}

/// Setup3 takes what Setup2 leaves. Its own stock is not used, whatever its
/// size: the block is the one of Setup2.
#[test]
fn a_setup_after_the_clipped_one_is_judged_against_the_block_it_stands_on() {
    let inside = || vec![("Inside", face(60.0, 14.5, None))];
    for unused in [FULL, OWN] {
        for between in [Vec::new(), inside()] {
            let n = between.len();
            let world = job(vec![first(), hold(OWN, between), carried([0.0; 3], unused.clone(), low("Face2"))]);
            let held = held(&world);
            assert_eq!(held.len(), 1 + n, "{unused:?}: {held:?}");
            assert!(held[n].contains("Face2") && held[n].contains("leaves standing to Z58"), "{held:?}");
        }
    }
}

/// With no holder in the way it is the cut itself that is held.
#[test]
fn a_long_tool_is_held_for_its_cut() {
    for turn in [[0.0; 3], [0.0, 0.0, 90.0]] {
        let world = job(vec![first(), hold(StockShape::Box { dx: 40.0, dy: 30.0, dz: 15.0 }, Vec::new()), carried(turn, FULL, low("Long"))]);
        names(&world, "Long", "Z58");
        assert!(beside(&world)[0].contains("cuts at Z14"), "{:?}", beside(&world));
        assert!(post(&world).is_err());
    }
}

/// The block of Setup2 is 50 x 30. A quarter turn makes it 30 x 50.
#[test]
fn the_block_turns_with_the_part() {
    let world = |block, own, unused| {
        let start = Hold { stock: block, ..first() };
        job(vec![start, hold(own, Vec::new()), carried([0.0, 0.0, 90.0], unused, low("Face2"))])
    };
    names(&world(FULL, StockShape::Box { dx: 50.0, dy: 30.0, dz: 15.0 }, FULL), "Face2", "Z58");
    // With no stock beside the block of Setup2 there is nothing to meet.
    let long = |dz| StockShape::Box { dx: 60.0, dy: 40.0, dz };
    let whole = world(long(60.0), long(15.0), OWN);
    assert!(beside(&whole).is_empty(), "{:?}", beside(&whole));
}

/// On its side the block is read up to a cell and a half too large, and that is
/// no stock beside it. The stock of Setup1 is.
#[test]
fn a_block_on_its_side_is_judged_too() {
    let on_side = |own| {
        let faces = vec![("Face2", face(70.0, 19.0, None))];
        beside(&job(vec![first(), hold(own, Vec::new()), carried([90.0, 0.0, 0.0], OWN, faces)]))
    };
    let small = on_side(OWN);
    assert!(small.len() == 1 && small[0].contains("Face2") && small[0].contains("Z37"), "{small:?}");
    let whole = || StockShape::Box { dx: 60.0, dy: 60.0, dz: 15.0 };
    assert!(on_side(whole()).is_empty(), "{:?}", on_side(whole()));
}

/// A leaned body is read larger than it is. With nothing beside the block of
/// Setup2, a deep path round it meets no stock of Setup1.
#[test]
fn a_leaned_block_has_no_stock_beside_it() {
    // Off the lattice, so that the body grows.
    let block = |dz| StockShape::Box { dx: 59.87, dy: 59.83, dz };
    let lean = |own| {
        let start = Hold { stock: block(60.0), ..first() };
        beside(&job(vec![start, hold(own, Vec::new()), carried([20.0, 0.0, 0.0], OWN, vec![("Face2", face(60.0, 2.0, None))])]))
    };
    assert!(lean(block(14.9)).is_empty(), "{:?}", lean(block(14.9)));
    assert_eq!(lean(OWN).len(), 1);
}

/// Setup2 has a tilted operation only. The simulation cannot cut it, and the
/// stock of Setup1 goes through that setup all the same. The turned hold is the
/// one of Setup1: a tilted plane needs a setup that holds the part as modelled.
#[test]
fn a_setup_with_only_a_tilted_operation_is_on_the_way() {
    let with = |more: Vec<(&'static str, OpParams)>| {
        let mut second = carried([0.0; 3], FULL, vec![("Tilted", tilted())]);
        second.ops.extend(more);
        job(vec![Hold { turn: [0.0, 0.0, 90.0], ..first() }, second, hold(OWN, low("Face2"))])
    };
    names_the_stock(&with(Vec::new()), "Face2");
    names_the_stock(&with(vec![("Upright", face(25.0, 58.0, None))]), "Face2");
}

/// Setup2 has no operation, and the simulation refuses the clip into Setup3: a
/// block from a model. The stock goes through Setup2, not past it.
#[test]
fn a_setup_with_no_operation_is_on_the_way_to_a_block_from_a_model() {
    let start = Hold { turn: [0.0, 0.0, 90.0], ..first() };
    let from_model = StockShape::FromModel { source: "casting".into() };
    names(&job(vec![start, carried([0.0; 3], FULL, Vec::new()), hold(from_model, vec![("Face2", face(45.0, 13.0, None))])]), "Face2", "Z58");
}

/// A turned part before a new block is not in the stock of the setups after it.
#[test]
fn a_turning_operation_before_a_new_block_hides_nothing() {
    let turning = OpParams::Facing {
        tolerance: 0.05, clearance_z: Height::fixed(70.0), top_z: Height::fixed(60.0), bottom_z: Height::fixed(59.0),
        stepdown: 0.5, feed: 150.0, plunge_feed: 80.0, picks: Default::default(),
    };
    let from_model = StockShape::FromModel { source: "casting".into() };
    let quarter = [0.0, 0.0, 90.0];
    let job = |first_ops: Vec<(&'static str, OpParams)>, lathe: bool| {
        let second = Hold { turn: quarter, ..first() };
        let third = Hold { turn: quarter, ..hold(from_model.clone(), vec![("Face2", face(45.0, 13.0, None))]) };
        job_with(vec![hold(StockShape::Cylinder { diameter: 60.0, height: 60.0 }, first_ops), second, third], |world, h| {
            if lathe {
                let load = LoadMachine::builtin(world, "Mill-turn").expect("machine");
                h.execute(world, load);
            }
        })
    };
    for world in [job(vec![("Turn1", turning.clone())], true), job(Vec::new(), true), job(Vec::new(), false)] {
        let held = held(&world);
        assert!(held.len() == 1 && held[0].contains("Face2") && held[0].contains("Z58"), "{held:?}");
    }
}

/// A probe goes down to its approach point by feed, beside the block, in stock.
#[test]
fn a_probe_on_its_way_down_meets_the_stock() {
    let probe = || probe([-20.0, 0.0, 15.0], ProbeDir::XPos, 1.0);
    let job = |ops| {
        let block = StockShape::Box { dx: 44.0, dy: 40.0, dz: 27.0 };
        job(vec![hold(block, vec![("Face1", face(25.0, 25.0, None))]), hold(OWN, ops)])
    };
    let world = job(vec![("Probe1", probe())]);
    let held_first = held(&world);
    assert!(held_first.len() == 1 && held_first[0].contains("Probe1") && held_first[0].contains("takes the probe at") && held_first[0].contains("Z25"), "{held_first:?}");
    // A Face that states the top of that stock takes it away first.
    let world = job(vec![("Down", face(45.0, 8.0, Some(25.0))), ("Probe1", probe())]);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}

/// The whole post, not only the clause.
#[test]
fn the_post_of_a_third_setup_is_refused() {
    let world = job(vec![first(), hold(OWN, Vec::new()), carried([0.0; 3], FULL, low("Face2"))]);
    let why = post(&world).expect_err("44 mm of stock stand in the way");
    assert!(why.contains("Face2") && why.contains("Z58"), "{why}");
}
