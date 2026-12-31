//! #9357: the block of an earlier setup in the same hold that has no operation. The
//! program is not held for it. A first rapid under its top, and a rapid into it,
//! give a note that names the setup and the two heights.
//! Gate map: covers app::operation::empty_block, app::operation::standing_top and app::operation::standing_path.
//! Provenance: our own blocks, our own numbers.

use super::own_block_copies::high;
use super::own_block_path::OWN;
use super::own_block_probed::{FULL, Hold, carried, hold, job, low, posts, top_face};
use super::own_block_in_standing_stock::{drill, generate, low_tops, post};
use super::standing_stock_gaps::{drill_in, next, no_cut};
use super::{CreateOperation, Height, History, OpParams, SrcRef, box_stock, model};
use camcraft_app::commands::{ActivateSetup, EditOperationParams, SetSetupMachine, SetSetupProbeWorkOffset, SetSetupWorkOffset, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::empty_block::{EMPTY_SETUP_BLOCK, warnings};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

/// The operation and the text of each note.
fn notes(world: &World) -> Vec<(String, String)> {
    warnings(world).into_iter().map(|w| (w.op, w.message)).collect()
}

#[track_caller]
fn one_note(world: &World, op: &str, parts: &[&str]) {
    let notes = notes(world);
    assert!(notes.len() == 1 && notes[0].0 == op && parts.iter().all(|p| notes[0].1.contains(p)), "{parts:?}: {notes:?}");
}

/// The job of the issue: the probe of Setup2 beside a cylinder of 228.5 in Setup1.
fn issue(clearance: Option<f64>) -> (World, History) {
    let (world, mut h) = no_cut(60.0, false);
    for name in ["Setup1", "Setup2"] {
        h.execute(&world, SetSetupMachine::builtin(&world, name, "Tormach PCNC 440").expect("machine"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 66.0, height: 228.5 }, Default::default()).expect("a cylinder"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let at = Location { pos: Point3::new(-4.0, 19.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 84.0, dy: 23.0, dz: 45.7 }, at).expect("its own block"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(2)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
    if let Some(z) = clearance {
        let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
        let mut params = model::operation_of(&world, &e).expect("an operation").params;
        if let OpParams::Probe { clearance_z, .. } = &mut params {
            *clearance_z = Height::fixed(z);
        }
        h.execute(&world, EditOperationParams::new(&world, "ProbeWCS1", params).expect("a clearance"));
    }
    generate(&world, &mut h, "ProbeWCS1");
    (world, h)
}

/// The note is in the finding of the gate, which MCP `verify` reads, and in the
/// answer of the post. It holds neither.
#[test]
fn the_probe_of_the_issue_posts_with_a_note() {
    let (world, _h) = issue(None);
    one_note(&world, "ProbeWCS1", &["setup 'Setup1'", "ends at Z 228.5 mm", "comes in at Z 70.7 mm", "raise the clearance", "delete setup 'Setup1' or its stock"]);
    assert_eq!(low_tops(&world, "ProbeWCS1"), Vec::<f64>::new(), "no finding that holds the post");
    let gate = posting::verification_report(&world);
    assert!(gate.warnings.iter().any(|w| w.kind == EMPTY_SETUP_BLOCK && w.op == "ProbeWCS1"), "{:?}", gate.warnings);
    let posted = posting::post_setup_unwritten(&world).expect("a note holds nothing");
    let found = posted.warning_findings();
    assert!(found.iter().any(|f| f["kind"] == EMPTY_SETUP_BLOCK && f["blocks_post"] == false), "{found:?}");
}

/// The rapid of the probe is on the top, and then over it.
#[test]
fn a_clearance_over_the_block_has_no_note() {
    one_note(&issue(Some(228.5)).0, "ProbeWCS1", &["comes in at Z 228.5 mm"]);
    let (world, _h) = issue(Some(231.0));
    assert!(notes(&world).is_empty(), "{:?}", notes(&world));
}

/// The first rapid is over the block at Z75, and a later one goes into it at Z17.
/// With an own block as wide, nothing of the first block is beside it.
#[test]
fn a_later_rapid_into_the_block_has_a_note() {
    let world = job(vec![hold(FULL, false, Vec::new()), hold(OWN, false, low())]);
    one_note(&world, "Face2", &["setup 'Setup1'", "ends at Z 60 mm", "move 1 rapids at Z17 into it"]);
    posts(&world);
    let wide = StockShape::Box { dx: 60.0, dy: 60.0, dz: 15.0 };
    let world = job(vec![hold(FULL, false, Vec::new()), hold(wide, false, low())]);
    assert!(notes(&world).is_empty(), "{:?}", notes(&world));
}

/// The first cut is in Setup2, inside the block of Setup1. The simulation starts at
/// that cut. Each operation has its own note.
#[test]
fn a_cut_after_the_empty_setup_does_not_hide_its_block() {
    let flat = StockShape::Box { dx: 44.0, dy: 44.0, dz: 15.0 };
    let world = job(vec![hold(FULL, false, Vec::new()), hold(flat, false, vec![("Small", high(0.0))]), hold(OWN, false, low())]);
    let notes = notes(&world);
    let face: Vec<_> = notes.iter().filter(|(op, _)| op == "Face2").collect();
    assert!(face.len() == 1 && face[0].1.contains("setup 'Setup1'") && face[0].1.contains("ends at Z 60 mm"), "{notes:?}");
}

/// A block that is not there, or that a law reads, has no note: the part is turned,
/// another machine, the first cut takes the block over, and a probe in Setup1.
#[test]
fn a_block_that_is_gone_or_read_has_no_note() {
    let turned = Hold { turn: 90.0, ..hold(OWN, false, low()) };
    let there = Hold { machine: Some("Tormach 770M"), ..hold(OWN, false, low()) };
    let rows = [
        ("turned", vec![hold(FULL, false, Vec::new()), turned]),
        ("another machine", vec![hold(FULL, false, Vec::new()), there]),
        ("taken over", vec![hold(FULL, false, Vec::new()), carried(top_face("Face1", 58.0)), hold(OWN, false, low())]),
        ("probed", vec![hold(FULL, true, Vec::new()), hold(OWN, false, low())]),
    ];
    for (row, holds) in rows {
        let world = job(holds);
        assert!(notes(&world).is_empty(), "{row}: {:?}", notes(&world));
    }
}

/// Setup2 has no operation and an old copy of a block of 60 that Setup1 does not
/// have now. Nobody set that copy, so it is no block. It is 60 wide, and it does
/// not take a narrower, higher block of Setup1 down.
#[test]
fn an_old_copy_in_an_empty_setup_is_no_block() {
    let (world, mut h) = no_cut(60.0, false);
    let first = |h: &mut History, side: f64, dz: f64| {
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
        box_stock(&world, h, side, side, dz);
    };
    first(&mut h, 40.0, 15.0);
    next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
    box_stock(&world, &mut h, 40.0, 40.0, 15.0);
    assert!(!camcraft_app::setup_stock::has_declared_stock(&world, Some("Setup2")));
    drill_in(&world, &mut h, "Drill3", 10.0);
    assert!(notes(&world).is_empty(), "{:?}", notes(&world));
    first(&mut h, 50.0, 80.0);
    one_note(&world, "Drill3", &["setup 'Setup1'", "ends at Z 80 mm"]);
}

/// A file of one operation has the notes of that operation only.
#[test]
fn a_line_names_its_operation() {
    let (world, mut h) = no_cut(60.0, false);
    box_stock(&world, &mut h, 40.0, 40.0, 15.0);
    drill_in(&world, &mut h, "Drill2", 10.0);
    h.execute(&world, CreateOperation::new(&world, "High2", "DR-0400", SrcRef::Stock, drill(50.0, 15.0)).expect("drill"));
    generate(&world, &mut h, "High2");
    let texts = |ops: &[&str]| camcraft_app::operation::empty_block::texts(&world, Some(&ops.iter().map(|o| (*o).to_owned()).collect::<Vec<_>>()));
    assert!(texts(&["Drill2"]).len() == 1 && texts(&["Drill2"])[0].starts_with("Drill2: setup 'Setup1'"), "{:?}", texts(&["Drill2"]));
    assert!(texts(&["High2"]).is_empty(), "{:?}", texts(&["High2"]));
    assert!(post(&world).is_ok(), "{:?}", post(&world));
}
