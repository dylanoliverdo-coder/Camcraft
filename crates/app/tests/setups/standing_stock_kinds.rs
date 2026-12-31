//! #9164: the standing stock for a rotary operation, behind an undercut cut, and
//! in a post that goes across at the top of the axis.
//! Gate map: covers app::operation::first_traverse_live and app::operation::standing_top.
//! Provenance: our own blocks, our own numbers.

use super::own_block_in_standing_stock::{ISSUE, face, generate, low_tops, names_top};
use super::standing_stock_gaps::{drill_in, next};
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, add_tool, at, box_stock, new_world};
use crate::common::rotary_bar::{Kind, laid, params};
use camcraft_app::commands::{AddTool, ChangeTool, ImportModel, SetPostOptions, SetSetupMachine, SetSetupPost, SetSetupWorkOffset, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::operation::SlotUndercutOp;
use camcraft_app::posting;
use camcraft_app::schema::{BetweenSetups, PostOptions, PostRef};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::ToolKind;
use flecs_ecs::prelude::World;

/// The stock tops for a Rotary Parallel about X on a bar of 14 x 14. With `rim`
/// Setup1 is a block of 60 x 40 x 40 round the same axis, faced to Z19.
fn rotary_tops(rim: bool, clearance: f64) -> Vec<f64> {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "EM-0400-2FL");
    add_tool(&world, &mut h, "BN-0600");
    let stock = |h: &mut History, dx: f64, side: f64| {
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy: side, dz: side }, at(0.0, 0.0, -0.5 * side)).expect("stock"));
    };
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    if rim {
        stock(&mut h, 60.0, 40.0);
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(Height::fixed(45.0), 19.0)).expect("face"));
        generate(&world, &mut h, "Face1");
        next(&world, &mut h, "Setup1", "Setup2", StockSource::Own);
    }
    stock(&mut h, 32.0, 14.0);
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid())));
    let mut p = params(Kind::Parallel);
    if let OpParams::RotaryParallel { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(clearance);
    }
    h.execute(&world, CreateOperation::new(&world, "Rotary", "BN-0600", SrcRef::Entity("bar".into()), p).expect("a rotary operation"));
    generate(&world, &mut h, "Rotary");
    low_tops(&world, "Rotary")
}

/// The work can stand at each angle, so the corner of the standing block counts:
/// hypot(20, 20) = 28.28 from the axis, and not its upright top of 19.
#[test]
fn a_rotary_kind_reads_the_standing_stock_swept_about_its_axis() {
    for clearance in [12.0, 23.0] {
        let tops = rotary_tops(true, clearance);
        assert!(!tops.is_empty() && tops.iter().all(|t| (28.28..29.5).contains(t)), "clearance {clearance}: {tops:?}");
    }
    // #9272: on the swept corner, and a step over it.
    let top = rotary_tops(true, 12.0)[0];
    assert_eq!(rotary_tops(true, top).len(), 1, "on the swept corner of {top}");
    assert_eq!(rotary_tops(true, top + 0.01), Vec::<f64>::new(), "a step over it");
    assert_eq!(rotary_tops(true, 30.0), Vec::<f64>::new(), "over the swept corner");
    assert_eq!(rotary_tops(false, 12.0), Vec::<f64>::new(), "the bar alone");
}

/// The rest gives an undercut no credit, so Setup1 stands to its uncut top of 60.
#[test]
fn a_block_that_only_an_undercut_runs_in_stands_to_its_top() {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "DR-0400");
    let cutter = camcraft_app::undercut::cutter(ToolKind::TSlot, 10.0, 6.0, 4.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "TS", cutter).expect("T-slot"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    box_stock(&world, &mut h, 60.0, 60.0, 60.0);
    let slot = OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-30.0, 0.0), b: Point2::new(30.0, 0.0), bulge: 0.0, width: 40.0, run_in: 15.0, neck_slot: 35.0,
        clearance_z: Height::fixed(80.0), retract_z: Some(Height::fixed(75.0)), top_z: Height::fixed(60.0), bottom_z: Height::fixed(48.0),
        stepover: 3.0, feed: 120.0, plunge_feed: 60.0, climb: true, picks: Default::default(),
    });
    h.execute(&world, CreateOperation::new(&world, "Slot1", "TS", SrcRef::Stock, slot).expect("the undercut"));
    generate(&world, &mut h, "Slot1");
    next(&world, &mut h, "Setup1", "Setup2", StockSource::Own);
    box_stock(&world, &mut h, 40.0, 40.0, 15.0);
    drill_in(&world, &mut h, "Drill2", 10.0);
    assert_eq!(low_tops(&world, "Drill2"), vec![60.0]);
}

/// Klartext goes to X/Y first and then down. The hold is the same one, and a
/// clearance over the standing stock posts. The hole is inside the own block: a
/// Face goes over its edge and into that stock, at each clearance (#9175).
#[test]
fn a_klartext_program_is_held_under_the_standing_stock() {
    for (clearance, held) in [(25.0, true), (65.0, false)] {
        let (world, mut h) = ISSUE.setups();
        for (i, setup) in ["Setup1", "Setup2"].into_iter().enumerate() {
            h.execute(&world, SetSetupMachine::builtin(&world, setup, "Fehlmann Picomax 55 (iTNC 530)").expect("machine"));
            h.execute(&world, SetSetupPost::new(&world, setup, Some(PostRef::Named("Heidenhain Klartext".into()))).expect("post"));
            h.execute(&world, SetSetupWorkOffset::new(&world, setup, Some(i)).expect("preset"));
        }
        for tool in ["EM-0400-2FL", "DR-0400"] {
            let slow = camcraft_app::tools::Tool { rpm: 8500.0, ..super::catalog_tool(tool) };
            h.execute(&world, ChangeTool::new(&world, tool, slow).expect("under the 9000 rpm of the machine"));
        }
        generate(&world, &mut h, "Face1");
        drill_in(&world, &mut h, "Drill2", clearance - 15.0);
        let split = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
        h.execute(&world, SetPostOptions::new(&world, split).expect("one file per setup"));
        assert_eq!(low_tops(&world, "Drill2"), if held { vec![58.0] } else { Vec::new() }, "clearance {clearance}");
        match klartext(&world) {
            Ok(programs) => assert!(!held && programs.len() == 2, "clearance {clearance} posts:\n{}", programs.join("\n")),
            Err(why) => assert!(held && why.contains("Drill2") && names_top(&why, 58.0), "clearance {clearance}: {why}"),
        }
    }
}

fn klartext(world: &World) -> Result<Vec<String>, String> {
    let dir = std::env::temp_dir().join(format!("camcraft-9164-klartext-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = posting::post_mounts(world, &dir.join("PLATE.H")).map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    out.map(|files| files.iter().map(|f| f.posted.program.clone()).collect())
}
