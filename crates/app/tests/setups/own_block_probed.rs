//! #9220: the program probes the block of a setup and cuts nothing there. The
//! next setup in the same hold has its own, smaller stock. The probed block
//! stands round it at its full height, and a rapid went into it.
//! Gate map: covers app::operation::standing_path, app::operation::standing_way and app::setup_stock_open.
//! Provenance: our own blocks, our own numbers.

use super::own_block_copies::high;
use super::own_block_path::{OWN, TOOL, face, held, post};
use super::{CreateOperation, CreateSetup, History, OpParams, SrcRef, add_tool, at, new_world};
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreatePatternFolder, DeleteEntity, ImportModel, RegenerateProgram, SetPatternInstanceEnabled,
    SetSetupMachine, SetSetupProbeWorkOffset, SetSetupStockSource, SetSetupWorkOffset, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{Height, SlotUndercutOp};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::ToolKind;
use flecs_ecs::prelude::World;

pub(super) const FULL: StockShape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 60.0 };

/// One setup: its stock (`None`: what the setup before it leaves), the turn of
/// the part, whether the program probes its work offset, and its operations.
pub(super) struct Hold {
    pub(super) stock: Option<StockShape>,
    /// Its own stock where it does not use it.
    pub(super) unused: Option<StockShape>,
    pub(super) turn: f64,
    pub(super) probed: bool,
    pub(super) machine: Option<&'static str>,
    pub(super) faces: Vec<(&'static str, OpParams)>,
}

pub(super) fn hold(stock: StockShape, probed: bool, faces: Vec<(&'static str, OpParams)>) -> Hold {
    Hold { stock: Some(stock), unused: None, turn: 0.0, probed, machine: None, faces }
}

/// A setup that takes what the one before it leaves.
pub(super) fn carried(faces: Vec<(&'static str, OpParams)>) -> Hold {
    Hold { stock: None, unused: None, turn: 0.0, probed: false, machine: None, faces }
}

/// The Face of the issue: it is entered at Z75, and its rapids go to Z17.
pub(super) fn low() -> Vec<(&'static str, OpParams)> {
    vec![("Face2", face(60.0, 14.0, None))]
}

pub(super) fn top_face(name: &'static str, cut_z: f64) -> Vec<(&'static str, OpParams)> {
    vec![(name, face(25.0, cut_z, None))]
}

pub(super) fn job(holds: Vec<Hold>) -> World {
    let (world, mut h) = (new_world(), History::default());
    // The part is under each cut; as the stock of a setup it is as high as `OWN`.
    let as_stock = holds.iter().any(|h| matches!(h.stock, Some(StockShape::FromModel { .. })));
    let high = if as_stock { 15.0 } else { 14.0 };
    h.execute(&world, ImportModel::from_mesh("casting", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, high))));
    add_tool(&world, &mut h, TOOL);
    add_tool(&world, &mut h, "PRB-0400");
    let cutter = camcraft_app::undercut::cutter(ToolKind::TSlot, 10.0, 6.0, 4.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "TS", cutter).expect("T-slot"));
    let names: Vec<String> = (1..=holds.len()).map(|i| format!("Setup{i}")).collect();
    for i in 0..holds.len() {
        let after = i.checked_sub(1).map(|p| names[p].as_str());
        h.execute(&world, CreateSetup::new(&world, None, after).expect("setup"));
    }
    for (i, (hold, name)) in holds.iter().zip(&names).enumerate() {
        if hold.turn != 0.0 {
            h.execute(&world, AlignPartToSetup::angles(&world, name, [0.0, 0.0, hold.turn]).expect("turn"));
        }
        if let Some(machine) = hold.machine {
            h.execute(&world, SetSetupMachine::builtin(&world, name, machine).expect("machine"));
        }
        h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("active"));
        if let Some(stock) = hold.stock.as_ref().or(hold.unused.as_ref()) {
            h.execute(&world, SetStock::new(&world, stock.clone(), at(0.0, 0.0, 0.0)).expect("stock"));
        }
        let source = if hold.stock.is_some() { StockSource::Own } else { StockSource::FromPrevious };
        if i > 0 && setup_stock::effective(&world, name) != Some(source) {
            h.execute(&world, SetSetupStockSource::new(&world, name, source).expect("source"));
        }
    }
    for (i, (hold, name)) in holds.into_iter().zip(&names).enumerate() {
        h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("active"));
        if hold.probed {
            h.execute(&world, SetSetupWorkOffset::new(&world, name, Some(i + 2)).expect("work offset"));
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some(name), true).expect("probe"));
        }
        for (op, params) in hold.faces {
            let tool = if matches!(params, OpParams::SlotUndercut(_)) { "TS" } else { TOOL };
            h.execute(&world, CreateOperation::new(&world, op, tool, SrcRef::Stock, params).expect("operation"));
        }
    }
    h.execute(&world, RegenerateProgram::new(&world));
    world
}

/// Face2 is held for a rapid at Z17 into stock that stands to `top`.
#[track_caller]
pub(super) fn held_at(world: &World, top: &str) {
    let held = held(world);
    let stands = format!("rapids at Z17 into stock that the setup before leaves standing to {top} beside");
    assert!(held.len() == 1 && held[0].contains("Face2") && held[0].contains(&stands), "{held:?}");
}

#[track_caller]
pub(super) fn posts(world: &World) {
    assert!(held(world).is_empty(), "{:?}", held(world));
    post(world).expect("no stock stands beside the block");
}

/// The two rows of the issue, and a block from a model.
#[test]
fn a_block_that_is_only_probed_holds_the_post() {
    let round = StockShape::Cylinder { diameter: 40.0, height: 15.0 };
    for own in [OWN, round, StockShape::FromModel { source: "casting".into() }] {
        let world = job(vec![hold(FULL, true, Vec::new()), hold(own.clone(), false, low())]);
        held_at(&world, "Z60");
        let why = post(&world).expect_err("46 mm of stock stand in the way");
        assert!(why.contains("Face2") && why.contains("Z60"), "{own:?}: {why}");
    }
}

/// `FULL` as a model whose top is there in the middle only (#9328). The probe touches
/// it, and no column shows the block round it. Setup1 has it, then Setup2.
#[test]
fn a_probed_block_from_an_open_mesh_holds_the_post() {
    let whole = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 60.0));
    let [a, b, c, d] = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)].map(|(x, y)| Point3::new(x, y, 60.0));
    let below = whole.facets.iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z < 60.0)).copied();
    let open: Vec<Triangle> = below.chain([Triangle::new(a, b, c), Triangle::new(a, c, d)]).collect();
    let open = Mesh { facets: open.into(), solids: Default::default() };
    for (mesh, name, why) in [
        (&whole, "Setup1", "standing to Z60"),
        (&whole, "Setup2", "standing to Z60"),
        (&open, "Setup1", "the stock of setup 'Setup1' is a model whose mesh is not closed"),
        (&open, "Setup2", "the stock of setup 'Setup2' is a model whose mesh is not closed"),
    ] {
        let mut holds = vec![hold(FULL, true, Vec::new()), hold(OWN, false, low())];
        if name == "Setup2" {
            holds.insert(0, hold(OWN, true, Vec::new()));
        }
        let world = job(holds);
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("blank", mesh.clone()));
        h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("active"));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, at(0.0, 0.0, 0.0)).expect("stock"));
        h.execute(&world, DeleteEntity::new(&world, "blank").expect("delete"));
        h.execute(&world, RegenerateProgram::new(&world));
        let held = held(&world);
        assert!(held.len() == 1 && held[0].contains(why), "{name}: {held:?}");
        post(&world).expect_err("43 mm of stock stand in the way");
    }
}

/// The own block is as wide as the probed one: nothing stands beside it.
#[test]
fn an_own_block_as_wide_as_the_probed_one_posts() {
    let wide = StockShape::Box { dx: 60.0, dy: 60.0, dz: 15.0 };
    for own in [FULL, wide] {
        let cut = if own == FULL { top_face("Face2", 58.0) } else { low() };
        posts(&job(vec![hold(FULL, true, Vec::new()), hold(own, false, cut)]));
    }
}

/// The control: with a cut in the probed setup, the stock stands to that cut.
#[test]
fn a_cut_in_the_probed_setup_counts() {
    held_at(&job(vec![hold(FULL, true, top_face("Face1", 58.0)), hold(OWN, false, low())]), "Z58");
}

/// The simulation starts at the cut in Setup2, and has no block of Setup1.
#[test]
fn a_cut_after_the_probed_setup_does_not_hide_its_block() {
    // The rapid goes down 2 mm beside the own block, with a tool of 4 mm: over the
    // block of Setup2 when that is 50 wide, and past its edge when it is 42 wide.
    for (wide, top) in [(50.0, "Z30"), (42.0, "Z60")] {
        let middle = StockShape::Box { dx: wide, dy: wide, dz: 30.0 };
        held_at(&job(vec![hold(FULL, true, Vec::new()), hold(middle, false, Vec::new()), hold(OWN, false, low())]), top);
    }
    let inside = vec![("Inside", face(60.0, 14.5, None))];
    let world = job(vec![hold(FULL, true, Vec::new()), hold(OWN, false, inside), hold(OWN, false, low())]);
    let held = held(&world);
    assert!(held.len() == 2 && held[0].contains("Inside") && held[1].contains("Face2") && held.iter().all(|p| p.contains("standing to Z60")), "{held:?}");
}

/// A block that is larger than the probed one before it stands too: with a cut the
/// simulation has it, and with a probe only it stands uncut.
#[test]
fn a_larger_block_after_the_probed_one_stands() {
    let small = || hold(OWN, true, Vec::new());
    held_at(&job(vec![small(), hold(FULL, false, top_face("Face1", 58.0)), hold(OWN, false, low())]), "Z58");
    held_at(&job(vec![small(), hold(FULL, true, Vec::new()), hold(OWN, false, low())]), "Z60");
    // The cut comes after the two: the second probed block stands in its way too.
    let high = StockShape::Box { dx: 44.0, dy: 44.0, dz: 40.0 };
    let held = held(&job(vec![small(), hold(FULL, true, Vec::new()), hold(high, false, top_face("Face1", 38.0)), hold(OWN, false, low())]));
    // Face1 goes past its own block into the probed one, and cuts it to Z38 there.
    assert!(held.len() == 2 && held[0].contains("Face1") && held[0].contains("standing to Z60"), "{held:?}");
    assert!(held[1].contains("Face2") && held[1].contains("standing to Z38"), "{held:?}");
}

/// Each stock can refuse by itself: only the last one here, then only the first one.
/// The other one stands too, and does not touch the tool.
#[test]
fn each_stock_refuses_where_the_other_one_does_not() {
    // The probed block ends at X22. The slot is at X23 to X27.
    let narrow = StockShape::Box { dx: 44.0, dy: 44.0, dz: 60.0 };
    let world = job(vec![hold(narrow, true, Vec::new()), hold(FULL, false, top_face("Face1", 58.0)), hold(OWN, false, vec![("Long", high(25.0))])]);
    let held = held(&world);
    assert!(held.len() == 1 && held[0].contains("Long") && held[0].contains("standing to Z58"), "{held:?}");
    // The simulation starts at the slot in Setup2. Beside the own block it has 2 mm of Z15.
    let flat = StockShape::Box { dx: 44.0, dy: 44.0, dz: 15.0 };
    held_at(&job(vec![hold(FULL, true, Vec::new()), hold(flat, false, vec![("Small", high(0.0))]), hold(OWN, false, low())]), "Z60");
}

/// A cut in a pattern folder with copy 1 off is made at copy 2 only. The simulation
/// does not count it. The probed block is uncut at X-25, and Z58 at X25, where copy 2 is.
#[test]
fn a_cut_at_another_copy_only_does_not_hide_the_probed_block() {
    for (x, off, top) in [(-25.0, Some(1), "Z60"), (25.0, Some(1), "Z58"), (-25.0, None, "Z58")] {
        let world = job(vec![hold(FULL, true, top_face("Face1", 58.0)), hold(OWN, false, vec![("Long", high(x))])]);
        let mut h = History::default();
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 40.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Face1".to_owned()]).expect("folder"));
        if let Some(n) = off {
            h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", n, false).expect("copy off"));
        }
        h.execute(&world, RegenerateProgram::new(&world));
        let held = held(&world);
        assert!(held.len() == 1 && held[0].contains("Long") && held[0].contains(&format!("standing to {top} ")), "{x} {off:?}: {held:?}");
    }
}

/// A copy of an operation is judged against the probed block at its own place (#9210).
#[test]
fn a_copy_beside_the_block_meets_the_probed_one() {
    for (by, copy) in [(8.0, true), (-8.0, false)] {
        let world = job(vec![hold(FULL, true, Vec::new()), hold(OWN, false, vec![("Long", high(17.0))])]);
        let mut h = History::default();
        let kind = PatternKind::Linear { dir: [f64::signum(by), 0.0, 0.0], count: 2, spacing: f64::abs(by) };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Long".to_owned()]).expect("folder"));
        h.execute(&world, RegenerateProgram::new(&world));
        let held = held(&world);
        let named = held.len() == 1 && held[0].contains("Long copy 2 (Pattern1)") && held[0].contains("standing to Z60");
        assert!(if copy { named } else { held.is_empty() }, "{by}: {held:?}");
    }
}

/// An undercut takes no column down, and the simulation starts after it.
#[test]
fn a_block_with_only_an_undercut_stands_uncut() {
    let slot = || OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-30.0, 0.0), b: Point2::new(30.0, 0.0), bulge: 0.0, width: 40.0, run_in: 15.0, neck_slot: 35.0,
        clearance_z: Height::fixed(80.0), retract_z: Some(Height::fixed(75.0)), top_z: Height::fixed(60.0), bottom_z: Height::fixed(48.0),
        stepover: 3.0, feed: 120.0, plunge_feed: 60.0, climb: true, picks: Default::default(),
    });
    held_at(&job(vec![hold(FULL, false, vec![("Slot1", slot())]), hold(OWN, false, low())]), "Z60");
}

/// The part goes to a different machine: the block there is a new one.
#[test]
fn a_probed_block_does_not_go_to_another_machine() {
    let there = |stock, probed, faces| Hold { machine: Some("Tormach 770M"), ..hold(stock, probed, faces) };
    let alone = job(vec![hold(FULL, true, Vec::new()), there(OWN, false, low())]);
    assert!(held(&alone).is_empty(), "{:?}", held(&alone));
    let lower = StockShape::Box { dx: 60.0, dy: 60.0, dz: 50.0 };
    held_at(&job(vec![hold(FULL, true, Vec::new()), there(lower.clone(), true, Vec::new()), there(OWN, false, low())]), "Z50");
    // The cut on the first machine is not in the block on the second one.
    let model = StockShape::FromModel { source: "casting".into() };
    for own in [OWN, model] {
        held_at(&job(vec![hold(FULL, false, top_face("Face1", 58.0)), there(lower.clone(), true, Vec::new()), there(own, false, low())]), "Z50");
    }
}

/// Setup2 is probed on its own stock, which nobody set: it is a copy of the stock
/// of Setup1, which is `FULL` then. Setup1 is probed or not entered at all, and
/// `later` is its stock after the copy. Setup3 has the Face of the issue.
fn copied_stock(first_probed: bool, later: Option<StockShape>) -> World {
    let world = job(vec![hold(FULL, first_probed, Vec::new())]);
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("setup"));
    if let Some(stock) = later {
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("active"));
        h.execute(&world, SetStock::new(&world, stock, at(0.0, 0.0, 0.0)).expect("stock"));
    }
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("setup"));
    for name in ["Setup2", "Setup3"] {
        if setup_stock::effective(&world, name) != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("source"));
        }
    }
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("active"));
    h.execute(&world, SetStock::new(&world, OWN, at(0.0, 0.0, 0.0)).expect("stock"));
    let (name, params) = low().remove(0);
    h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, params).expect("operation"));
    h.execute(&world, RegenerateProgram::new(&world));
    assert!(!setup_stock::has_declared_stock(&world, Some("Setup2")), "Setup2 has a copy");
    let copy = camcraft_app::model::stock_world_aabb_for(&world, Some("Setup2")).expect("a stock");
    assert!(copy.max.z > 59.0, "the copy is the first block: {copy:?}");
    world
}

/// No block of the size of the copy was there.
#[test]
fn an_old_copy_of_a_stock_is_no_block() {
    let world = copied_stock(true, Some(OWN));
    // The probe itself is refused by name: it expects the top of the old copy.
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}

/// The first setup that the program enters stands on its copy: no block is before it.
#[test]
fn a_copy_of_a_stock_is_the_block_of_the_first_probed_setup() {
    held_at(&copied_stock(false, None), "Z60");
}

/// Setup2 is probed and stands on what Setup1 leaves, which is its whole block.
/// Its own stock is not used, whatever its size.
#[test]
fn a_probed_setup_that_takes_the_stock_before_it_stands_on_that_block() {
    for unused in [None, Some(OWN)] {
        let second = Hold { stock: None, unused, ..hold(FULL, true, Vec::new()) };
        held_at(&job(vec![hold(FULL, false, Vec::new()), second, hold(OWN, false, low())]), "Z60");
    }
}

/// A turn of the part with its own stock is a new block. The probed block before
/// it is gone, and the probed new one stands.
#[test]
fn a_new_block_ends_the_probed_one() {
    let turned = |stock, probed, faces| Hold { turn: 90.0, ..hold(stock, probed, faces) };
    posts(&job(vec![hold(FULL, true, Vec::new()), turned(OWN, false, low())]));
    held_at(&job(vec![hold(OWN, true, Vec::new()), turned(FULL, true, Vec::new()), turned(OWN, false, low())]), "Z60");
    // The cut of Setup1 is not in the new block, so it says nothing about it.
    let model = StockShape::FromModel { source: "casting".into() };
    held_at(&job(vec![hold(FULL, false, top_face("Face1", 58.0)), turned(FULL, true, Vec::new()), turned(model, false, low())]), "Z60");
}

/// Setup1 has a block and no operation: the program does not show that the block
/// is there. The post is not held, and a note says it (#9357, `empty_setup_block`).
#[test]
fn a_block_that_the_program_never_enters_is_not_read() {
    posts(&job(vec![hold(FULL, false, Vec::new()), hold(OWN, false, low())]));
}
