//! #9102: a slot in a second setup that carries the stock was refused
//! (shank/holder collides with the part) while the same slot in one
//! setup posted. Measured on current main the reported asymmetry no
//! longer stands: the job's geometry gives every row a real shank graze.
//! The graze is deep stock, not an edge sliver: the job cuts the slot
//! 20 mm deep (bottom Z 10) but the tool's flutes reach 15 mm, and the
//! 8 mm shank stands 1 mm wider than the 6 mm cutter on each side.
//! Every slot wall stands at Z 30, so once the tip drops below Z 14 the
//! shank band meets every wall down to the bottom: Slot1 and Slot2 meet
//! the 0.99 mm graze in solid wall, touching no edge, and up to 13.1 mm
//! of stock stands at the corners beside Slot3's round end. The 40 mm
//! width of the block has no part in the graze. Law (c5) (#9000) reads
//! the stock beside the channel and refuses the post in every
//! placement, so all four rows of the issue now give the same answer:
//! refused. A carried slot whose shank really meets material Setup1
//! left standing stays refused in both rows (Done means #3). The four
//! control rows pin the other side: the same placements cut 14 mm
//! deep, inside the flutes, post with no shank hit.
//! Provenance: our own fixtures (carried_verify.rs's shape) over the
//! plain re-clamp practice; specced from the job of issue #9102. No
//! vendor material consulted.
//!
//! Gate map (#9102): covers app::operation (job, carried_stock,
//! generate), app::posting (the gate's cached warnings), sim::verify
//! (the reach laws, read through Generate).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupRelative, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0600-4FL";

/// The block of the issue: 100 x 40 x 30, centred on the origin in XY,
/// Z 0..30, so the top stands at Z 30.
fn block(world: &World) -> SetStock {
    let at = Location { pos: Point3::ZERO, ..Default::default() };
    SetStock::new(world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, at).expect("stock")
}

/// The bottom Z of the issue: 20 mm deep, past the 15 mm flutes.
const BOTTOM: f64 = 10.0;

/// One of the three slots of the issue: along Y 0..20 at X `x`, `w`
/// wide, top Z 30, bottom `bottom`, stepdown 4, the stock as its
/// source.
fn slot(x: f64, w: f64, bottom: f64) -> OpParams {
    OpParams::Slot {
        links: Links::PLANAR,
        a: Point2::new(x, 0.0),
        b: Point2::new(x, 20.0),
        width: w,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: Some(Height::fixed(35.0)),
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(bottom),
        stepdown: 4.0,
        stepover: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

/// A slot of the job: (name, X, width).
type SlotSpec = (&'static str, f64, f64);

const SLOT1: SlotSpec = ("Slot1", -30.0, 26.0);
const SLOT2: SlotSpec = ("Slot2", 30.0, 26.0);
const SLOT3: SlotSpec = ("Slot3", 0.0, 40.0);

/// The world of the issue: the block, the tool, Setup1, and Setup2
/// (linked "Same as", no turn) with the same declared block. Each slot
/// is created and generated where it stands: `s1` in Setup1 first, then
/// `s2` in Setup2. An empty `s1` leaves Setup1 with the block and no
/// cuts; an empty `s2` leaves no Setup2 at all.
fn document(s1: &[SlotSpec], s2: &[SlotSpec], bottom: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, block(&world));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    for (name, x, w) in s1 {
        create_and_generate(&mut h, &world, name, *x, *w, bottom);
    }
    if !s2.is_empty() {
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as"));
        h.execute(&world, block(&world));
        for (name, x, w) in s2 {
            create_and_generate(&mut h, &world, name, *x, *w, bottom);
        }
    }
    (world, h)
}

fn create_and_generate(h: &mut History, world: &World, name: &'static str, x: f64, w: f64, bottom: f64) {
    let op = CreateOperation::new(world, name, TOOL, SrcRef::Stock, slot(x, w, bottom)).expect("create");
    h.execute(world, op);
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// The ShankHit warnings of one op, as (move, part).
fn shank_hits(world: &World, name: &str) -> Vec<(usize, bool)> {
    let path = model::toolpath_of(world, &model::find_by_name(world, name).expect("op")).expect("path");
    path
        .warnings
        .iter()
        .filter_map(|w| match w {
            Warning::ShankHit { at, part, .. } => Some((*at, *part)),
            _ => None,
        })
        .collect()
}

/// Post the program of every setup, held in memory: the whole gate
/// (mount, stream, verification, engine run) with nothing written, so
/// the tests share no folder. The error text is the refusal of the
/// post gate.
fn post(world: &World) -> Result<(), String> {
    posting::post_setup_unwritten(world).map(|_| ())
}

/// One row of the issue, through Generate and the post: the same answer
/// as every other row. Every slot of the job carries its shank graze on
/// the standing material beside its channel, and the post gate refuses
/// the program by name. The failure text carries every conviction of
/// every slot and the refusal text.
fn row_refused(world: &World, what: &str) {
    let mut report = String::new();
    for name in ["Slot1", "Slot2", "Slot3"] {
        let hits = shank_hits(world, name);
        if hits.is_empty() {
            report.push_str(&format!("{name} carries no shank hit\n"));
        }
    }
    match post(world) {
        Ok(()) => report.push_str("post accepted a program with a real shank graze\n"),
        Err(e) if e.contains("shank/holder") => {}
        Err(e) => report.push_str(&format!("post refused by another name: {e}\n")),
    }
    assert!(report.is_empty(), "{what}: the rows do not give the same answer:\n{report}");
}

/// Row 1 of the issue: all three slots in Setup1. The graze stands in
/// one setup as well: the program is refused.
#[test]
fn row1_three_slots_in_one_setup_is_refused() {
    let (world, _h) = document(&[SLOT1, SLOT2, SLOT3], &[], BOTTOM);
    row_refused(&world, "row 1");
}

/// Row 2 of the issue: Setup1 holds the block and no cuts, all three
/// slots stand in the carried Setup2. The same answer: refused.
#[test]
fn row2_three_slots_in_the_carried_setup_is_refused() {
    let (world, _h) = document(&[], &[SLOT1, SLOT2, SLOT3], BOTTOM);
    row_refused(&world, "row 2");
}

/// Row 3 of the issue: Slot3 in Setup1, Slots 1 and 2 in the carried
/// Setup2. The same answer: refused.
#[test]
fn row3_first_slot_setup1_two_carried_is_refused() {
    let (world, _h) = document(&[SLOT3], &[SLOT1, SLOT2], BOTTOM);
    row_refused(&world, "row 3");
}

/// Row 4 of the issue: Slots 1 and 2 in Setup1, Slot3 in the carried
/// Setup2. The same answer as row 1: refused.
#[test]
fn row4_two_setup1_one_carried_is_refused() {
    let (world, _h) = document(&[SLOT1, SLOT2], &[SLOT3], BOTTOM);
    row_refused(&world, "row 4");
}

/// One control row: no slot of the job carries a shank hit, and the
/// post gate accepts the program.
fn row_posts(world: &World, what: &str) {
    let mut report = String::new();
    for name in ["Slot1", "Slot2", "Slot3"] {
        let hits = shank_hits(world, name);
        if !hits.is_empty() {
            report.push_str(&format!("{name} carries {} shank hits\n", hits.len()));
        }
    }
    if let Err(e) = post(world) {
        report.push_str(&format!("post refused a job with no graze: {e}\n"));
    }
    assert!(report.is_empty(), "{what}:\n{report}");
}

/// The control of the four placements: the same job cut 14 mm deep
/// (bottom Z 16), inside the 15 mm flutes. The shank band stays above
/// the standing walls: no row carries a shank hit, and every program
/// posts. A refusal law that fails a job with no graze fails here.
#[test]
fn the_four_placements_cut_inside_the_flutes_post() {
    let inside = 16.0; // 14 mm deep; the flutes reach 15 mm
    let (world, _h) = document(&[SLOT1, SLOT2, SLOT3], &[], inside);
    row_posts(&world, "control row 1");
    let (world, _h) = document(&[], &[SLOT1, SLOT2, SLOT3], inside);
    row_posts(&world, "control row 2");
    let (world, _h) = document(&[SLOT3], &[SLOT1, SLOT2], inside);
    row_posts(&world, "control row 3");
    let (world, _h) = document(&[SLOT1, SLOT2], &[SLOT3], inside);
    row_posts(&world, "control row 4");
}

/// Done means #3: a carried slot whose shank really meets material
/// Setup1 left standing stays refused. A 6 mm slot is narrower than
/// the 8 mm shank of the tool: at every depth its walls stand inside
/// the shank band, and the island between the two outer slots (X -17..17)
/// is the material Setup1 leaves for it. The refusal stands in the
/// carried setup and in one setup alike - the same answer.
#[test]
fn a_carried_slot_whose_shank_really_hits_stays_refused() {
    let narrow = ("Slot3", 0.0, 6.0);
    let (world, _h) = document(&[SLOT1, SLOT2], &[narrow], BOTTOM);
    let hits = shank_hits(&world, "Slot3");
    assert!(!hits.is_empty(), "the real shank hit went free: {:?}", shank_hits(&world, "Slot3"));
    let err = post(&world).expect_err("the real shank hit posted");
    assert!(err.contains("shank/holder"), "{err}");
    // The same job in one setup refuses the same way.
    let (world1, _h1) = document(&[SLOT1, SLOT2, narrow], &[], BOTTOM);
    let hits1 = shank_hits(&world1, "Slot3");
    assert!(!hits1.is_empty(), "the real shank hit went free in Setup1: {hits1:?}");
    let err1 = post(&world1).expect_err("the real shank hit posted");
    assert!(err1.contains("shank/holder"), "{err1}");
}
