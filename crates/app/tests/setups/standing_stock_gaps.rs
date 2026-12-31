//! #9164: the standing stock along each tool axis, round a rotary, and where the
//! rest chain counts no cut before the clip.
//! Gate map: covers app::operation::first_traverse_live and app::operation::standing_top.
//! Provenance: our own blocks, our own machine, our own numbers.

use super::own_block_in_standing_stock::{ISSUE, Job, drill, face, generate, held_at, low_tops};
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, add_tool, box_stock, new_world};
use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, ImportModel, LoadMachine, SetSetupMachine, SetSetupProbeWorkOffset, SetSetupStockSource, SetSetupWorkOffset, SetStock, SetStockSourceOnly};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::Tilt;
use camcraft_app::setup_stock::{StockSource, effective, incoming};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

fn plane(clearance: f64, cut: f64, a_deg: f64, b_deg: f64) -> OpParams {
    let mut p = face(Height::fixed(clearance), cut);
    if let OpParams::Face { tilt, .. } = &mut p {
        *tilt = Some(Tilt { basis_version: 1, a_deg, b_deg, origin: [0.0; 3] });
    }
    p
}

/// The top of a block along the axis (sin b, 0, cos b): `half` wide to each
/// side, from Z0 to `high`. Past 90 degrees the axis points down.
fn along(b_deg: f64, half: f64, high: f64) -> f64 {
    let (s, c) = b_deg.to_radians().sin_cos();
    half * s.abs() + (high * c).max(0.0)
}

/// The law reads the standing block of 60 x 60 x 58 along each axis: never
/// lower than it is, and not more than a cell higher.
#[test]
fn a_plane_past_ninety_degrees_reads_the_lower_end_of_the_stock() {
    let mut bad = Vec::new();
    for b in [30.0, 60.0, 90.0, 100.0, 120.0, 135.0, 150.0] {
        let (own, real) = (along(b, 20.0, 15.0), along(b, 30.0, 58.0));
        for (clearance, held) in [(0.5 * (own + real), true), (real + 1.5, false)] {
            let (world, mut h) = ISSUE.setups();
            h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, plane(clearance, own - 1.0, 0.0, b)).expect("a tilted face"));
            generate(&world, &mut h, "Face2");
            let tops = low_tops(&world, "Face2");
            if tops.is_empty() == held || !tops.iter().all(|t| (real - 1e-6..real + 1.0).contains(t)) {
                bad.push(format!("B {b}, clearance {clearance:.2}: {tops:?}, the stock is at {real:.2}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A new setup after `before`, active, with this source.
pub(super) fn next(world: &World, h: &mut History, before: &str, name: &str, source: StockSource) {
    h.execute(world, CreateSetup::new(world, None, Some(before)).expect("a setup"));
    if effective(world, name) != Some(source) {
        h.execute(world, SetSetupStockSource::new(world, name, source).expect("the source"));
    }
    h.execute(world, ActivateSetup::new(world, Some(name)).expect("activate"));
}

pub(super) fn drill_in(world: &World, h: &mut History, name: &str, over: f64) {
    h.execute(world, CreateOperation::new(world, name, "DR-0400", SrcRef::Stock, drill(over, 15.0)).expect("drill"));
    generate(world, h, name);
}

/// The part goes to another machine by a carry that is refused, and gets its own
/// block there. The block of Setup1 goes with it.
#[test]
fn a_refused_carry_before_the_clip_reads_the_block_that_goes_with_the_part() {
    let (world, mut h) = ISSUE.setups();
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from the setup before"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"));
    next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
    box_stock(&world, &mut h, 40.0, 40.0, 15.0);
    drill_in(&world, &mut h, "Drill3", 10.0);
    assert_eq!(low_tops(&world, "Drill3"), vec![60.0]);
}

/// Setup3 takes what Setup2 leaves: the rim of Setup1 still stands.
#[test]
fn a_carry_after_the_clip_still_reads_the_rim() {
    let (world, mut h) = ISSUE.drilled();
    next(&world, &mut h, "Setup2", "Setup3", StockSource::FromPrevious);
    drill_in(&world, &mut h, "Drill3", 10.0);
    assert_eq!(low_tops(&world, "Drill3"), vec![58.0]);
}

/// Setup1 with a block of 60 x 60 x `high` and no cut, probed when `probed`;
/// Setup2 in the same hold, active, with its own stock.
pub(super) fn no_cut(high: f64, probed: bool) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "DR-0400");
    add_tool(&world, &mut h, "PRB-0400");
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    box_stock(&world, &mut h, 60.0, 60.0, high);
    if probed {
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(2)).expect("G55"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("the probe"));
    }
    next(&world, &mut h, "Setup1", "Setup2", StockSource::Own);
    (world, h)
}

/// Setup1 only probes its block, so nothing cuts it: it stands to 60 round the
/// block, or the model, of Setup2. With no operation in Setup1 the program
/// starts on the block of Setup2: it posts, with a note (#9357). An equal outline
/// covers the first block.
#[test]
fn a_block_that_the_program_only_probes_stands_to_its_top() {
    let own = |world: &World, h: &mut History, model: bool, half: f64| {
        if model {
            h.execute(world, ImportModel::from_mesh("blank", cube(Point3::new(-half, -half, 0.0), Point3::new(half, half, 15.0))));
            h.execute(world, SetStock::new(world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("a model as stock"));
        } else {
            box_stock(world, h, 2.0 * half, 2.0 * half, 15.0);
        }
    };
    let rows = [(true, false, 20.0, true), (true, true, 20.0, true), (false, false, 20.0, false), (false, true, 20.0, false), (true, false, 30.0, false), (true, true, 30.0, false)];
    for (probed, model, half, held) in rows {
        let (world, mut h) = no_cut(60.0, probed);
        own(&world, &mut h, model, half);
        drill_in(&world, &mut h, "Drill2", 10.0);
        let expected = if held { vec![60.0] } else { Vec::new() };
        assert_eq!(low_tops(&world, "Drill2"), expected, "probed {probed}, model {model}, {half}");
        let notes = camcraft_app::operation::empty_block::warnings(&world);
        assert_eq!(notes.len(), usize::from(!probed), "probed {probed}, model {model}, {half}: {notes:?}");
        assert!(notes.iter().all(|n| n.op == "Drill2" && n.message.contains("'Setup1'") && n.message.contains("Z 60 mm")), "{notes:?}");
        if !probed && !model {
            assert!(super::own_block_in_standing_stock::post(&world).is_ok(), "{:?}", super::own_block_in_standing_stock::post(&world));
        }
    }
}

/// A post is held by the probed block as by a cut one.
#[test]
fn the_post_is_held_by_a_block_that_is_only_probed() {
    let (world, mut h) = no_cut(60.0, true);
    generate(&world, &mut h, "ProbeWCS1");
    box_stock(&world, &mut h, 40.0, 40.0, 15.0);
    drill_in(&world, &mut h, "Drill2", 10.0);
    held_at(&world, "Drill2", 60.0).unwrap_or_else(|why| panic!("{why}"));
}

/// The simulation refuses the tilted cut of Setup2. The program never runs in
/// Setup1, so its higher block is not read.
#[test]
fn a_setup_that_the_program_does_not_run_in_is_not_read() {
    let (world, mut h) = no_cut(100.0, false);
    box_stock(&world, &mut h, 60.0, 60.0, 60.0);
    h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, plane(90.0, 58.0, 15.0, 0.0)).expect("a tilted face"));
    generate(&world, &mut h, "Face2");
    next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
    box_stock(&world, &mut h, 40.0, 40.0, 15.0);
    drill_in(&world, &mut h, "Drill3", 10.0);
    assert!(incoming(&world, "Setup3").is_err(), "the simulation refuses the tilted cut");
    assert_eq!(low_tops(&world, "Drill3"), vec![60.0]);
}

/// Setup2 cuts the block of Setup1, which has no operation, and the simulation
/// refuses that cut. The block is in the program, so it holds, and has no note.
#[test]
fn a_carried_block_of_an_empty_setup_is_read() {
    let (world, mut h) = no_cut(60.0, false);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from the setup before"));
    h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, plane(90.0, 58.0, 15.0, 0.0)).expect("a tilted face"));
    generate(&world, &mut h, "Face2");
    next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
    box_stock(&world, &mut h, 40.0, 40.0, 15.0);
    drill_in(&world, &mut h, "Drill3", 10.0);
    assert!(incoming(&world, "Setup3").is_err(), "the simulation refuses the tilted cut");
    assert_eq!(low_tops(&world, "Drill3"), vec![60.0]);
    let notes = camcraft_app::operation::empty_block::warnings(&world);
    assert!(notes.is_empty(), "{notes:?}");
}

/// Setup1 is faced to 19.5 and Setup2 has an equal block: the rim round the
/// block of Setup3 is the one of the simulation, not the uncut 20.
#[test]
fn a_rim_after_two_equal_blocks_is_the_one_of_the_simulation() {
    let job = Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [60.0, 60.0, 20.0], over: 10.0 };
    let (world, mut h) = job.drilled();
    next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
    box_stock(&world, &mut h, 40.0, 40.0, 10.0);
    h.execute(&world, CreateOperation::new(&world, "Drill3", "DR-0400", SrcRef::Stock, drill(5.0, 10.0)).expect("drill"));
    generate(&world, &mut h, "Drill3");
    assert_eq!(low_tops(&world, "Drill3"), vec![19.5]);
}

/// A table that turns the work about X, with B in the head.
const TABLE_A: &str = r#"{
  "general": { "model": "TEST 9164", "vendor": "Camcraft", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [
    { "id": "base", "name": "table", "type": "table", "parts": [
      { "id": "crl", "name": "X", "type": "linear", "travel": { "min": -200.0, "max": 200.0 }, "parts": [
        { "id": "sld", "name": "Y", "type": "linear", "travel": { "min": -200.0, "max": 200.0 } } ] },
      { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -100.0, "max": 300.0 }, "safe_retract": 0.0, "parts": [
        { "id": "rb", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "travel": { "min": -120.0, "max": 120.0 }, "parts": [
          { "id": "hed", "name": "head", "type": "head", "spindle": { "min_speed": 50.0, "max_speed": 15000.0 } } ] } ] },
      { "id": "ra", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": -120.0, "max": 120.0 } }
    ] } ] } },
  "controller": { "synced_configuration": { "parts": {
    "X": { "coordinate": 0 }, "Y": { "coordinate": 1 }, "Z": { "coordinate": 2 }, "A": { "coordinate": 3 }, "B": { "coordinate": 4 } } } },
  "tooling": { "number_of_tools": 24 }
}"#;

/// The table can stand at each angle when the first traverse runs. The corner of
/// the standing stock is hypot(30, 58) = 65.3 from the line of A; on the plane of
/// A 60 it is only at 58 cos 60 + 30 sin 60 = 55.0. The own block turns to 25.
#[test]
fn a_table_that_turns_the_work_reads_the_standing_stock_at_each_angle() {
    // #9272: then on the corner that the first row reads, and a step over it.
    let mut corner = 0.0;
    for (over, held) in [(60.0, true), (67.0, false), (0.0, true), (0.01, false)] {
        let clearance = if over < 1.0 { corner + over } else { over };
        let (world, mut h) = ISSUE.setups();
        let machine = camcraft_app::machine::parse_mch(TABLE_A).expect("the machine");
        h.execute(&world, LoadMachine::new(&world, "test-9164.mch".into(), Some(machine)).expect("load"));
        h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, plane(clearance, 20.0, 60.0, 0.0)).expect("a tilted face"));
        generate(&world, &mut h, "Face2");
        let tops = low_tops(&world, "Face2");
        assert_eq!(!tops.is_empty(), held, "clearance {clearance}: {tops:?}");
        assert!(tops.iter().all(|t| (65.2..66.5).contains(t)), "clearance {clearance}: {tops:?}");
        corner = tops.first().copied().unwrap_or(corner);
    }
}

/// The own stock is a model of these boxes, each from its low to its high corner.
fn model_stock(world: &World, h: &mut History, boxes: &[[f64; 6]]) {
    let facets = boxes.iter().flat_map(|[x0, y0, z0, x1, y1, z1]| cube(Point3::new(*x0, *y0, *z0), Point3::new(*x1, *y1, *z1)).facets.to_vec()).collect();
    h.execute(world, ImportModel::from_mesh("blank", Mesh::from_facets(facets)));
    h.execute(world, SetStock::new(world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("a model as stock"));
    h.execute(world, SetStockSourceOnly::new(world, true).expect("raw stock only"));
}

/// A model with a gap from X5 to X27: the rim of Setup1 stands there. A body
/// inside another one counts two times in the volume, so the sum of the volumes
/// is not under the box round the model. It is still no model of a box.
#[test]
fn a_body_inside_a_body_does_not_fill_the_gap_of_a_model() {
    const WIDE: [f64; 6] = [-30.0, -30.0, 0.0, 5.0, 30.0, 12.9];
    const END: [f64; 6] = [27.0, -30.0, 0.0, 30.0, 30.0, 15.0];
    const INSIDE: [f64; 6] = [-29.5, -29.5, 0.2, 4.5, 29.5, 12.7];
    for probed in [false, true] {
        for boxes in [&[WIDE, END][..], &[WIDE, END, INSIDE]] {
            let (world, mut h) = if probed { no_cut(60.0, true) } else { ISSUE.setups() };
            if probed {
                generate(&world, &mut h, "ProbeWCS1");
            }
            model_stock(&world, &mut h, boxes);
            drill_in(&world, &mut h, "Drill2", 10.0);
            let what = format!("probed {probed}, {} bodies", boxes.len());
            assert_eq!(low_tops(&world, "Drill2"), vec![60.0], "{what}");
            held_at(&world, "Drill2", 60.0).unwrap_or_else(|why| panic!("{what}: {why}"));
        }
    }
}

/// Setup2 takes the uncut block of Setup1 (100 high) and faces all of it to 58.
/// The simulation starts on that block, so its uncut top is not read as well.
#[test]
fn a_block_that_the_first_cut_takes_over_is_read_as_it_is_cut() {
    for probed in [false, true] {
        for (over, held) in [(55.0, false), (10.0, true)] {
            let (world, mut h) = no_cut(100.0, probed);
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from the setup before"));
            h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face(Height::fixed(110.0), 58.0)).expect("face"));
            generate(&world, &mut h, "Face2");
            next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
            box_stock(&world, &mut h, 40.0, 40.0, 15.0);
            drill_in(&world, &mut h, "Drill3", over);
            let expected = if held { vec![58.0] } else { Vec::new() };
            assert_eq!(low_tops(&world, "Drill3"), expected, "probed {probed}, clearance {}", 15.0 + over);
        }
    }
}

/// Setup1 is cut, and its block is gone: Setup2 starts on a new block of 60 on
/// another machine, or in another hold, and only probes it. Setup3 cuts a model
/// inside that block, so the simulation starts on the model. The block of Setup2
/// is after the first cut of the program and before the start of the simulation.
#[test]
fn a_block_between_the_first_cut_and_the_start_of_the_simulation_stands() {
    for other_machine in [true, false] {
        for (over, held) in [(5.0, true), (55.0, false)] {
            let job = Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [60.0, 60.0, 60.0], over: 10.0 };
            let (world, mut h) = job.setups();
            add_tool(&world, &mut h, "PRB-0400");
            if other_machine {
                h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"));
            } else {
                let part = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 5.0));
                h.execute(&world, ImportModel::from_mesh("part", part));
                h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
                h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("a new block"));
            }
            h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(2)).expect("G55"));
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
            next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
            model_stock(&world, &mut h, &[[-20.0, -20.0, 0.0, 20.0, 20.0, 15.0]]);
            h.execute(&world, CreateOperation::new(&world, "Face3", "EM-0400-2FL", SrcRef::Stock, face(Height::fixed(80.0), 14.0)).expect("face"));
            generate(&world, &mut h, "Face3");
            next(&world, &mut h, "Setup3", "Setup4", StockSource::Own);
            box_stock(&world, &mut h, 36.0, 36.0, 15.0);
            drill_in(&world, &mut h, "Drill4", over);
            let expected = if held { vec![60.0] } else { Vec::new() };
            assert_eq!(low_tops(&world, "Drill4"), expected, "another machine {other_machine}, {over} over the block");
        }
    }
}
