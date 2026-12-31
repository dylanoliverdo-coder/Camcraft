//! #9212: an operation in a pattern folder counts on a drilled hole, or on a
//! lowered stock, only where each enabled copy has it. The path is planned one
//! time and posted at each copy: a tap, a thread mill, a drill and a mill went
//! into solid at copy 2, and the program posted.
//!
//! Each job is generated and posted through the application, and each copy is
//! read by a height field of our own (`pattern_ahead/field.rs`).
//!
//! Gate map: covers app::rest (copies, pilots, plan, staged, sources, across),
//! app::operation (job, run_job, stamp), app::posting (the hold of a stale one).
//! Provenance: our own tests, specced from the table of the issue.

use camcraft_app::cl::{ThreadHand, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::links::{Approach, Links};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, OpType, SrcRef, seed_params};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::{Location, PatternDef, PatternKind};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

#[path = "pattern_ahead/declared.rs"]
mod declared;
#[path = "pattern_ahead/edges.rs"]
mod edges;
#[path = "pattern_ahead/field.rs"]
mod field;
#[path = "pattern_ahead/first.rs"]
mod first;
#[path = "pattern_ahead/good.rs"]
mod good;
#[path = "pattern_ahead/narrow_9319.rs"]
mod narrow_9319;
#[path = "pattern_ahead/next_part_9434.rs"]
mod next_part_9434;
#[path = "pattern_ahead/rest.rs"]
mod rest;
#[path = "pattern_ahead/stale.rs"]
mod stale;
#[path = "pocket_support/mod.rs"]
mod pocket_support;
#[path = "thread_support/mod.rs"]
mod thread_support;

use field::{Field, Seen};
use thread_support as ts;

const TOP: f64 = 20.0;
const OP: &str = "M1";
const AHEAD: &str = "A1";
const APART: f64 = 60.0;
const ROW: PatternKind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: APART };

/// One operation of a job with its tool.
#[derive(Clone)]
struct Op {
    tool: Tool,
    src: SrcRef,
    p: OpParams,
}

/// The stock: its size along X, its middle in X, and its top.
#[derive(Clone, Copy)]
struct Block {
    long: f64,
    at: f64,
    top: f64,
}

/// A block of 40 x 40 about the first place.
const BLOCK: Block = Block { long: 40.0, at: 0.0, top: TOP };
/// One plate that holds two places.
const PLATE: Block = Block { long: 100.0, at: 30.0, top: TOP };

fn cat(name: &str) -> Tool {
    ts::catalog_tool(name)
}

fn op(tool: &str, p: OpParams) -> Op {
    Op { tool: cat(tool), src: SrcRef::Entity("part".into()), p }
}

fn world(b: Block, part: Mesh) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, ImportModel::from_mesh("part", part));
    let at = Location { pos: Point3::new(b.at, 0.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: b.long, dy: 40.0, dz: b.top }, at).expect("stock"));
    (world, h)
}

fn generate(world: &World, h: &mut History, name: &str) -> Result<Toolpath, String> {
    h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    Ok(path_of(world, name))
}

fn path_of(world: &World, name: &str) -> Toolpath {
    model::toolpath_of(world, &model::find_by_name(world, name).expect("op")).expect("a path").path.clone()
}

fn add(world: &World, h: &mut History, name: &str, o: &Op) -> Result<Toolpath, String> {
    let tool = format!("T-{name}");
    h.execute(world, AddTool::new(world, &tool, o.tool.clone()).expect("tool"));
    h.execute(world, CreateOperation::new(world, name, &tool, o.src.clone(), o.p.clone()).map_err(|e| e.to_string())?);
    generate(world, h, name)
}

/// The job without a folder: the paths of the operation ahead and of `o`. A drill reads the tap after it, so it is made again.
fn job(b: Block, what: &str, ahead: &Op, o: &Op) -> (World, History, Toolpath, Toolpath) {
    job_of(part(), b, what, ahead, o)
}

fn job_of(part: Mesh, b: Block, what: &str, ahead: &Op, o: &Op) -> (World, History, Toolpath, Toolpath) {
    let (w, mut h) = world(b, part);
    add(&w, &mut h, AHEAD, ahead).unwrap_or_else(|e| panic!("{what}, ahead: {e}"));
    let alone = add(&w, &mut h, OP, o).unwrap_or_else(|e| panic!("{what}: {e}"));
    let first = generate(&w, &mut h, AHEAD).unwrap_or_else(|e| panic!("{what}, ahead: {e}"));
    assert_eq!(status(&w, OP), OpStatus::Ok, "{what}");
    post(&w).unwrap_or_else(|e| panic!("{what}: the job without a folder: {e}"));
    (w, h, first, alone)
}

/// The folder can show a block that the operations ahead of it did not know, so they are out of date one time (#9299). They are made
/// again here, in order: each test reads its own operation, and no hold of the post is the one of a stale path ahead.
fn folder(world: &World, h: &mut History, kind: &PatternKind, members: &[&str]) {
    let ahead = camcraft_app::setup::operation_order(world).into_iter().map(|(n, _)| n).take_while(|n| !members.contains(&n.as_str()));
    let ahead: Vec<String> = ahead.filter(|n| status(world, n) == OpStatus::Ok).collect();
    let names: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
    h.execute(world, CreatePatternFolder::new(world, kind, Default::default(), &names).unwrap_or_else(|e| panic!("folder: {e}")));
    for name in ahead.iter().filter(|n| status(world, n) == OpStatus::Stale).collect::<Vec<_>>() {
        h.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}")));
    }
}

fn change(world: &World, member: &str, edit: impl Fn(&mut PatternDef)) {
    let (key, mut def) = folder_of_member(world, member).expect("a folder");
    edit(&mut def);
    model::find_by_name(world, &key).expect("the folder").entity_view(world).set(def);
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

fn post(world: &World) -> Result<String, String> {
    let dir = tempfile::tempdir().expect("a folder");
    let cps = posting::builtin_post_text("Fanuc").expect("a built-in post");
    posting::post_script(world, &dir.path().join("out.nc"), cps).map(|p| p.program).map_err(|e| e.to_string())
}

/// A drill of `d` at each `x`, its point down to `tip`, from the R plane `r` over a mouth at `mouth`.
fn drill(d: f64, xs: &[f64], (r, mouth, tip): (f64, f64, f64)) -> Op {
    let mut p = ts::drill(0.5 * d, tip);
    if let OpParams::Drill { top_z, clearance_z, holes, .. } = &mut p {
        (*top_z, *clearance_z) = (Height::fixed(r), Height::fixed(35.0));
        *holes = xs.iter().map(|x| Hole { xy: Point2::new(*x, 0.0), entry_z: mouth, ..holes[0] }).collect();
    }
    Op { tool: ts::tap_drill(d), src: SrcRef::Entity("part".into()), p }
}

fn tap() -> Op {
    let mut o = drill(5.0, &[0.0], (TOP, TOP, 9.0));
    if let OpParams::Drill { cycle, feed, plunge_feed, .. } = &mut o.p {
        (*cycle, *feed, *plunge_feed) = (CycleChoice::Tap, 500.0, 500.0);
    }
    Op { tool: cat("TAP-M6"), ..o }
}

fn thread() -> Op {
    op(ts::MULTI, ts::thread(ts::R_M8, None, ThreadHand::Right, true))
}

fn face(top: f64) -> Op {
    let mut p = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } = &mut p {
        (*clearance_z, *cut_z, *top_z, *stepdown, *stepover) = (Height::fixed(35.0), Height::fixed(TOP), Some(Height::fixed(top)), Some(3.0), 4.0);
    }
    Op { src: SrcRef::Stock, ..op("EM-1000-4FL", p) }
}

/// A mill of 4 mm in a room of 18 mm from `top` to Z12, 4 mm a level.
fn mill(kind: OpType, top: f64, bottom: f64, predrilled: bool) -> Op {
    let mut p = seed_params(kind.ordinal());
    let way = Links { approach: Approach { predrilled, ..Approach::DEFAULT }, ..Links::PLANAR };
    let hop = Some(Height::fixed(top + 2.0));
    match &mut p {
        OpParams::Circular { center, radius, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, .. } => {
            (*center, *radius, *stock_to_leave, *stepdown, *stepover) = (Point2::new(0.0, 0.0), 9.0, 0.0, 4.0, 1.6);
            (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(35.0), hop, Height::fixed(top), Height::fixed(bottom));
        }
        OpParams::Slot { a, b, width, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, helix_radius, links, .. } => {
            (*a, *b, *width, *stock_to_leave) = (Point2::new(-5.0, 0.0), Point2::new(5.0, 0.0), 10.0, 0.0);
            (*stepdown, *stepover, *entry, *helix_radius, *links) = (4.0, 1.6, Entry3D::Helix, 1.0, way);
            (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(35.0), hop, Height::fixed(top), Height::fixed(bottom));
        }
        _ => panic!("no such mill"),
    }
    op("EM-0400-2FL", p)
}

/// The rows of the issue: what is ahead, and what is in the folder.
fn rows() -> Vec<(&'static str, f64, Op, Op)> {
    let pocket = || mill(OpType::Circular, TOP, 16.0, false);
    let high = TOP + 6.0;
    vec![
        ("a tap after its drill", TOP, drill(5.0, &[0.0], (TOP, TOP, 4.0)), tap()),
        ("a thread mill after its drill", TOP, drill(6.6, &[0.0], (TOP, TOP, 4.0)), thread()),
        ("a drill in the floor of a room", TOP, mill(OpType::Circular, TOP, 12.0, false), drill(4.0, &[0.0], (13.0, 12.0, 5.0))),
        ("a drill after a Face", high, face(high), drill(5.0, &[0.0], (TOP + 2.0, TOP, 5.0))),
        ("Circular after a Face", high, face(high), mill(OpType::Circular, TOP, 12.0, false)),
        ("Slot after a Face", high, face(high), mill(OpType::Slot, TOP, 12.0, false)),
        ("Circular in a room", TOP, pocket(), mill(OpType::Circular, 16.0, 12.0, false)),
        ("Slot in a room", TOP, pocket(), mill(OpType::Slot, 16.0, 12.0, false)),
        ("Slot down a drilled hole", TOP, drill(6.0, &[0.0], (TOP, TOP, 4.0)), mill(OpType::Slot, TOP, 12.0, true)),
    ]
}

fn part() -> Mesh {
    ts::disc_with_hole(10.5)
}

/// A part as high as the plate, between the holes and with its middle at Y0: the plate turned over about it is at the same place.
fn beside() -> Mesh {
    camcraft_app::geometry::cube(Point3::new(28.0, -2.0, 0.0), Point3::new(32.0, 2.0, TOP))
}

/// The post holds nothing of the operation: else its path in no folder is the answer in a folder too.
fn clean(world: &World) {
    let t = model::toolpath_of(world, &model::find_by_name(world, OP).expect("op")).expect("a path");
    assert!(t.warnings.is_empty() && t.path.notes.iter().all(|n| !n.contains("declared stock")), "{:?} {:?}", t.warnings, t.path.notes);
}

/// The copy as the program leaves it: what is ahead cuts it first, or not.
fn read(top: f64, ahead: Option<(&Toolpath, f64)>, path: &Toolpath, r: f64) -> Seen {
    let mut stock = Field::new(top);
    if let Some((path, r)) = ahead {
        stock.cut(path, r);
    }
    stock.cut(path, r)
}

/// With the hole or the lowered stock at the first place only, copy 2 is refused by its number, held at the post, or safe.
#[test]
fn a_copy_without_the_cut_ahead_never_goes_into_solid() {
    for (what, top, ahead, o) in rows() {
        let (w, mut h, _, alone) = job(Block { top, ..BLOCK }, what, &ahead, &o);
        folder(&w, &mut h, &ROW, &[OP]);
        assert_eq!(status(&w, OP), OpStatus::Stale, "{what}: the folder makes the path stale");
        let held = post(&w).expect_err("the old path is held");
        assert!(held.contains(OP), "{what}: {held}");
        match generate(&w, &mut h, OP) {
            Err(why) => assert!(why.contains("copy 2") && why.contains("Pattern1") && why.contains(AHEAD), "{what}: {why}"),
            Ok(path) => {
                let seen = read(top, None, &path, 0.5 * o.tool.diameter);
                let safe = seen.rapid < 0.05 && seen.plunge <= 4.0 + 1e-6 && seen.side <= 4.0 + 1e-6;
                let posted = post(&w);
                assert!(safe || posted.is_err(), "{what}: posted, and at copy 2 {seen:?}");
                assert!(path.moves != alone.moves || posted.is_err(), "{what}: the path of the first place is posted");
                assert!(path.notes.iter().any(|n| n.contains("copy 2")), "{what}: {:?}", path.notes);
            }
        }
    }
}

/// The table: a tool that goes only where a hole is, and a rapid under the stock, are refused with the number of the copy.
#[test]
fn the_refusal_names_the_copy_and_what_is_missing() {
    for (what, top, ahead, o) in rows().into_iter().take(4) {
        let (w, mut h, _, _) = job(Block { top, ..BLOCK }, what, &ahead, &o);
        folder(&w, &mut h, &ROW, &[OP]);
        let why = generate(&w, &mut h, OP).expect_err(what);
        assert!(why.contains("not drilled yet") || why.contains("would cross uncut stock"), "{what}: {why}");
        let said = format!("invalid machining parameters: copy 2 of pattern folder 'Pattern1' does not have what '{AHEAD}' cuts at the first one, so that does not count: ");
        assert!(why.contains(&said) && why.contains(&format!("put '{AHEAD}' in the folder too")), "{what}: {why}");
    }
}
