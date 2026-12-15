//! #6544: a two-setup job whose second setup lays the part on its back posts
//! to the iTNC 530 Klartext post as one program per setup. The turned setup
//! used to stop the post with `unsupported parameter PartTurn`. Now its
//! program carries the clamp note and the setup's own preset (cycle 247),
//! and the upright setup's program is as it was.
//!
//! Provenance: our own fixtures on the synthetic facing job of the parent
//! file; no vendor material.
//! Gate map: covers app::posting (part_turn, post_mounts), app::setup_align,
//! assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetPostOptions, SetSetupMachine, SetSetupPost, SetSetupWorkOffset, SetStock,
};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{BetweenSetups, PostOptions, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::{posting, tools, world::new_world};
use flecs_ecs::prelude::World;

use super::{MILL, POST};

const TOOL: &str = "EM-0600-4FL";
const NOTE: &str = "PART TURNED IN THIS SETUP - CLAMP IT AS THE SETUP STATES";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// Setup1 upright, Setup2 laid on its back (a half turn about X) when
/// `flip`; each with its own preset, one generated face each, one file per
/// setup.
fn two_setups(flip: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("Block", cube(Point3::ZERO, Point3::new(40.0, 40.0, 19.5))));
    let (name, mut tool) = tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("tool");
    tool.rpm = 3500.0;
    h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    for i in 1..=2 {
        let setup = format!("Setup{i}");
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, SetSetupMachine::builtin(&world, &setup, MILL).expect("machine"));
        h.execute(&world, SetSetupPost::new(&world, &setup, Some(PostRef::Named(POST.into()))).expect("post"));
        // Its own preset: the second setup is preset 2 (#6385 is the shared-preset default).
        h.execute(&world, SetSetupWorkOffset::new(&world, &setup, Some(i - 1)).expect("preset"));
        if i == 2 && flip {
            h.execute(&world, AlignPartToSetup::angles(&world, &setup, [180.0, 0.0, 0.0]).expect("flip"));
        }
        let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let op = format!("Face{i}");
        h.execute(&world, CreateOperation::new(&world, &op, TOOL, SrcRef::Stock, face()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, &op).expect("generate"));
    }
    let next = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
    h.execute(&world, SetPostOptions::new(&world, next).expect("one file per setup"));
    world
}

/// The program of each setup, in order.
fn programs(world: &World, tag: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("camcraft-6544-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let files = posting::post_mounts(world, &dir.join("PLATE.H")).unwrap_or_else(|e| panic!("{tag} must post: {e}"));
    let out = files.iter().map(|f| f.posted.program.clone()).collect();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

#[test]
fn a_flipped_second_setup_posts_to_klartext_as_its_own_program() {
    let upright = programs(&two_setups(false), "upright");
    let flipped = programs(&two_setups(true), "flipped");
    assert_eq!((upright.len(), flipped.len()), (2, 2));
    // The upright setup's program is as it was, and neither upright program says "turned".
    assert_eq!(flipped[0], upright[0], "Setup1 is untouched by Setup2's turn");
    assert!(!upright[1].contains(NOTE), "{}", upright[1]);
    // The flipped setup's program: its own face, its own preset, the clamp note.
    let nc = &flipped[1];
    assert!(nc.contains("Face2") && !nc.contains("Face1"), "{nc}");
    assert!(nc.contains(&format!("; {NOTE}")), "{nc}");
    assert!(nc.contains("CYCL DEF 247 DATUM SETTING ~\n  Q339=+2"), "the second setup's preset: {nc}");
    assert!(nc.contains("BEGIN PGM") && nc.contains("END PGM"), "{nc}");
    // The same words as the upright setup's program, apart from the note.
    let words = |p: &str| -> Vec<String> {
        p.lines().filter(|l| !l.contains(NOTE) && !l.starts_with("  Q")).map(|l| l.split_once(' ').map_or(l, |(_, r)| r).to_string()).collect()
    };
    assert_eq!(words(nc).len(), words(&upright[1]).len(), "one note more, nothing else");
}
