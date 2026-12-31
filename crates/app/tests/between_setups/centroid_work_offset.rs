//! #9793: two setups with the same tool on `Centroid CNC12 Mill` (both
//! `G54 -> G55` and `G54 -> G54`) retract Z safely before any setup-change
//! stop or new-offset XY move, and emit explicit `G00 X.. Y..` then
//! `G00 Z..` positioning in `Face2` before cutting.
//! Provenance: our own fixtures over our own commands; no vendor material.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupWorkOffset, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::SrcRef;
use camcraft_app::schema::{BetweenSetups, Location};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use super::{choose, doc, face, post_as, TOOL};

#[test]
fn centroid_mill_same_tool_across_g54_and_g55_positions_xy_before_z_and_feed() {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup1"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default())
            .expect("setup1 stock"),
    );
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face()).expect("create Face1"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate Face1"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup2"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("Setup2 G55"));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
            Location { pos: Point3::new(0.0, 56.0, 0.0), ..Location::default() },
        )
        .expect("setup2 stock"),
    );
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, face()).expect("create Face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate Face2"));

    for mode in [BetweenSetups::Pause, BetweenSetups::Continue] {
        if mode != BetweenSetups::Pause {
            choose(&world, &mut h, mode);
        }
        let nc = post_as(&world, "Centroid CNC12 Mill", &format!("centroid-9793-{}", mode.word()))
            .expect("Centroid CNC12 Mill posts");
        let lines: Vec<&str> = nc.lines().collect();
        let i_face2 = lines.iter().position(|l| *l == "; Face2").expect("; Face2");
        if mode == BetweenSetups::Pause {
            let i_ret = lines[..i_face2].iter().position(|l| *l == "G91 G28 Z0.").expect("Pause retract before M00");
            let i_note = lines[..i_face2].iter().position(|l| *l == "; SETUP CHANGE - NEXT: Setup2").expect("SETUP CHANGE note");
            let i_m00 = lines[..i_face2].iter().position(|l| *l == "M00").expect("M00");
            assert!(i_ret < i_note && i_note < i_m00, "{mode:?}: retract -> note -> M00:\n{nc}");
        } else {
            let i_ret = lines[i_face2..].iter().position(|l| *l == "G91 G28 Z0.").expect("Continue retract before G55");
            let i_g55 = lines[i_face2..].iter().position(|l| *l == "G90 G55").expect("G90 G55");
            assert!(i_ret < i_g55, "{mode:?}: retract -> G90 G55:\n{nc}");
        }
        let face2 = &lines[i_face2..];
        assert!(face2.contains(&"G90 G55"), "{mode:?} missing G90 G55:\n{nc}");
        let i_xy = face2.iter().position(|l| *l == "G00 X-32. Y28.").unwrap_or_else(|| {
            panic!("{mode:?}: Face2 missing G00 X-32. Y28.:\n{nc}")
        });
        let i_z25 = face2.iter().position(|l| *l == "G00 Z25.").unwrap_or_else(|| {
            panic!("{mode:?}: Face2 missing G00 Z25.:\n{nc}")
        });
        let i_feed = face2.iter().position(|l| l.starts_with("G01 ")).expect("Face2 G01");
        assert!(i_xy < i_z25 && i_z25 < i_feed, "{mode:?}: expected XY then Z25 before G01:\n{face2:?}");
    }
}

#[test]
fn centroid_mill_two_setups_in_same_g54_under_pause_optional_stop_and_continue() {
    let (world, mut h) = doc();
    for (mode, stop_word) in [
        (BetweenSetups::Pause, Some("M00")),
        (BetweenSetups::OptionalStop, Some("M01")),
        (BetweenSetups::Continue, None),
    ] {
        if mode != BetweenSetups::Pause {
            choose(&world, &mut h, mode);
        }
        let nc = post_as(&world, "Centroid CNC12 Mill", &format!("centroid-9793-g54-{}", mode.word()))
            .expect("Centroid CNC12 Mill posts");
        let lines: Vec<&str> = nc.lines().collect();
        let i_face2 = lines.iter().position(|l| *l == "; Face2").expect("; Face2");
        if let Some(stop) = stop_word {
            let i_ret = lines[..i_face2].iter().position(|l| *l == "G91 G28 Z0.").expect("retract before stop");
            let i_note = lines[..i_face2].iter().position(|l| *l == "; SETUP CHANGE - NEXT: Setup2").expect("SETUP CHANGE");
            let i_stop = lines[..i_face2].iter().position(|l| *l == stop).expect("stop word");
            assert!(i_ret < i_note && i_note < i_stop, "{mode:?}: retract -> note -> {stop}:\n{nc}");
            let face2 = &lines[i_face2..];
            let i_xy = face2.iter().position(|l| l.starts_with("G00 X") && l.contains(" Y")).expect("Face2 XY rapid");
            let i_z25 = face2.iter().position(|l| *l == "G00 Z25.").expect("Face2 G00 Z25.");
            let i_feed = face2.iter().position(|l| l.starts_with("G01 ")).expect("Face2 G01");
            assert!(i_xy < i_z25 && i_z25 < i_feed, "{mode:?}: expected XY then Z25 before G01:\n{face2:?}");
        } else {
            assert!(!nc.contains("SETUP CHANGE") && !nc.contains("M00") && !nc.contains("M01"), "{mode:?} no stop:\n{nc}");
        }
    }
}
