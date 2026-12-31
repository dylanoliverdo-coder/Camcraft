//! #9266: a model stock cut in one setup and carried into a turned setup must
//! keep its cuts across quarter turns, non-quarter turns (`30°` Z) and tilted
//! turns (`30°` X), with or without pattern folders, for both carried probes and
//! standing-stock rapid checks.
//! Gate map: covers app::operation::setup_probe_aim, app::operation::standing_way, app::rest::standing, app::stock_sim_carry and sim::stock_sim::carry.
//! Provenance: our own model-stock fixtures, cut heights, and turn angles.

use super::own_block_copy_off::{copied, probe_target_z};
use super::own_block_in_standing_stock::low_tops;
use super::own_block_path::{face, post};
use super::own_block_probed::top_face;
use super::{CreateOperation, CreateSetup, GenerateOperation, History, SrcRef, add_tool, new_world};
use camcraft_app::commands::{
    ActivateSetup, AlignPartToSetup, DeleteOperation, ImportModel, RegenerateProgram,
    SetSetupProbeWorkOffset, SetSetupStockSource, SetSetupWorkOffset, SetStock,
    SetStockSourceOnly,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

fn model_world(angles: [f64; 3], folder: bool, first_on: bool) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "EM-0400-2FL");
    add_tool(&world, &mut h, "PRB-0400");
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 8.0))));
    h.execute(&world, ImportModel::from_mesh("model_block", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "model_block".into() }, Default::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(25.0, 14.0, None)).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried"));
    if angles != [0.0, 0.0, 0.0] {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", angles).expect("turn"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2 active"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
    h.execute(&world, RegenerateProgram::new(&world));
    if folder {
        copied(&world, "Face1", [1.0, 0.0, 0.0], (2, 1.0), first_on);
    }
    (world, h)
}

#[test]
fn model_stock_turned_across_setups_keeps_prior_cuts_for_probe() {
    for (angles, folder, first_on) in [
        ([0.0, 0.0, 0.0], false, false),
        ([0.0, 0.0, 0.0], true, false),
        ([0.0, 0.0, 90.0], false, false),
        ([0.0, 0.0, 90.0], true, false),
        ([0.0, 0.0, 30.0], false, false),
        ([0.0, 0.0, 30.0], true, false),
        ([0.0, 0.0, 30.0], true, true),
        ([0.0, 0.0, 45.0], true, false),
    ] {
        let (world, _) = model_world(angles, folder, first_on);
        let z = probe_target_z(&world);
        assert!((z - 14.0).abs() < 1e-4, "angles={angles:?} folder={folder} first_on={first_on}: expected Z14.0, got {z}");
    }
    for folder in [false, true] {
        let (world, mut h) = model_world([30.0, 0.0, 0.0], folder, false);
        let z_cut = probe_target_z(&world);
        h.execute(&world, DeleteOperation::new(&world, "Face1").expect("delete"));
        h.execute(&world, RegenerateProgram::new(&world));
        let z_uncut = probe_target_z(&world);
        assert!(z_cut < 16.0 && z_uncut - z_cut > 6.0, "tilt 30 X folder={folder}: z_cut={z_cut}, z_uncut={z_uncut}");
    }
}

/// A partial cut in Setup1 only lowers the slot; after a 30° turn the probe
/// at WCS center reads the cut depth while a clearance move in Setup2 still
/// sees uncut Z20 outside the slot (low_tops reads 20 at Z19, empty at Z21).
#[test]
fn model_stock_partial_cut_turned_30_deg_keeps_both_cut_and_uncut_heights() {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "EM-0400-2FL");
    add_tool(&world, &mut h, "PRB-0400");
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 8.0))));
    h.execute(&world, ImportModel::from_mesh("model_block", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "model_block".into() }, Default::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    let slot = OpParams::Slot {
        links: Links::PLANAR, a: Point2::new(-5.0, 0.0), b: Point2::new(5.0, 0.0), width: 10.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0), retract_z: Some(Height::fixed(22.0)), top_z: Height::fixed(20.0), bottom_z: Height::fixed(14.0),
        stepdown: 6.0, stepover: 4.0, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Plunge, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 0.0, picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Slot1", "EM-0400-2FL", SrcRef::Stock, slot).expect("slot"));
    h.execute(&world, GenerateOperation::new(&world, "Slot1").expect("generate"));
    copied(&world, "Slot1", [1.0, 0.0, 0.0], (2, 1.0), false);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 30.0]).expect("turn 30"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2 active"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
    h.execute(&world, RegenerateProgram::new(&world));

    let z = probe_target_z(&world);
    assert!((z - 14.0).abs() < 1e-4, "expected Z14.0 at slot center, got {z}");

    for (clearance, held) in [(19.0, true), (21.0, false)] {
        let mut p = top_face("Cut2", 18.0).pop().expect("face").1;
        if let OpParams::Face { clearance_z, .. } = &mut p {
            *clearance_z = Height::fixed(clearance);
        }
        h.execute(&world, CreateOperation::new(&world, "Cut2", "EM-0400-2FL", SrcRef::Stock, p).expect("face2"));
        h.execute(&world, GenerateOperation::new(&world, "Cut2").expect("gen2"));
        let tops = low_tops(&world, "Cut2");
        assert_eq!(!tops.is_empty(), held, "clearance {clearance}: {tops:?}");
        assert!(tops.iter().all(|t| (*t - 20.0).abs() < 1e-4), "clearance {clearance}: {tops:?}");
        h.execute(&world, DeleteOperation::new(&world, "Cut2").expect("del"));
    }
}

/// Standing stock along `carry::walk` and `standing_way` (`Setup2` turned `30°` Z,
/// with or without a folder over the cap, -> `Setup3` Own block): `Face1`'s cut
/// on `FromModel` stays at `Z14.0` rather than reading uncut `Z20.0`.
#[test]
fn model_stock_turned_30_deg_stays_cut_in_standing_way() {
    let setup3 = |over_cap: bool, delete_face1: bool, clearance: f64| -> World {
        let (world, mut h) = model_world([0.0, 0.0, 30.0], false, false);
        if delete_face1 {
            h.execute(&world, DeleteOperation::new(&world, "Face1").expect("del"));
        }
        if over_cap {
            h.execute(&world, CreateOperation::new(&world, "FolderOverCap", "EM-0400-2FL", SrcRef::Stock, face(25.0, 19.0, None)).expect("overcap"));
            h.execute(&world, GenerateOperation::new(&world, "FolderOverCap").expect("gen"));
            copied(&world, "FolderOverCap", [1.0, 0.0, 0.0], (258, 0.01), true);
        }
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("Setup3 active"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 30.0, dz: 10.0 }, Default::default()).expect("own"));
        let mut p = top_face("Cut3", 9.0).pop().expect("face").1;
        if let OpParams::Face { clearance_z, .. } = &mut p {
            *clearance_z = Height::fixed(clearance);
        }
        h.execute(&world, CreateOperation::new(&world, "Cut3", "EM-0400-2FL", SrcRef::Stock, p).expect("face3"));
        h.execute(&world, GenerateOperation::new(&world, "Cut3").expect("gen3"));
        world
    };
    for (clearance, held) in [(13.5, true), (15.0, false)] {
        let tops = low_tops(&setup3(false, false, clearance), "Cut3");
        assert_eq!(!tops.is_empty(), held, "normal standing clearance {clearance}: {tops:?}");
        assert!(tops.iter().all(|t| (*t - 14.0).abs() < 1e-4), "normal standing clearance {clearance}: {tops:?}");
    }
    let why_cut = post(&setup3(true, false, 13.5)).expect_err("Z14 standing stock blocks Cut3");
    assert!(why_cut.contains("Cut3") && why_cut.contains("Z14") && !why_cut.contains("Z20"), "standing_way lost Face1: {why_cut}");
    let why_uncut = post(&setup3(true, true, 13.5)).expect_err("uncut Z20 blocks Cut3");
    assert!(why_uncut.contains("Cut3") && why_uncut.contains("Z20"), "expected uncut Z20: {why_uncut}");
}
