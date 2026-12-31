//! #8946: a 2D program over stock that stands over the retract plane. The
//! post held it, because a link on the retract plane goes through that stock
//! by a rapid. Each such link goes over the clearance plane now, and the
//! program posts with the cuts of the plan. Where a link comes down on stock
//! that stands, or a law of the finished path refuses the lift, the plan goes
//! out as it is and the post holds it as before.
//!
//! Provenance: our own rectangle and stock. No vendor material.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, DxfOptions, EditPatternFolder, GenerateOperation, History, ImportDxf, LoadMachine,
    PatternEdit, SetPatternInstanceEnabled, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::links::Link;
use camcraft_app::machine::Machine;
use camcraft_app::machining2d::{AdaptiveMethod, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{
    FeatureSel, GeoSel, Height, LIFTED_NOTE, OpParams, OpStatus, OpType, SrcRef, seed_params, stale_reason, status_of,
};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, pattern_folder, posting, project};
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-0600-4FL";
/// The top of the stock, 2 mm over the retract plane and 3 mm over the Top.
const STOCK: f64 = 10.0;
const RETRACT: f64 = 8.0;
const TOP: f64 = 7.0;
const CLEARANCE: f64 = 20.0;

/// A `w` x `h` rectangle about the origin in a 40 x 40 stock to `stock`.
fn world(w: f64, h: f64, stock: f64) -> (World, History) {
    drawn(&[rectangle(w, h, 0.0)], stock)
}

/// The corners of a `w` x `h` rectangle about the origin, turned by `turn` radians.
fn rectangle(w: f64, h: f64, turn: f64) -> [(f64, f64); 4] {
    let (x, y) = (w / 2.0, h / 2.0);
    let (sin, cos) = turn.sin_cos();
    let um = |v: f64| (v * 1e3).round() / 1e3;
    [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(x, y)| (um(x * cos - y * sin), um(x * sin + y * cos)))
}

/// `outlines` in a 40 x 40 stock to `stock`; one inside another is an island.
fn drawn(outlines: &[[(f64, f64); 4]], stock: f64) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut hist = History::default();
    let shape = StockShape::Box { dx: 40.0, dy: 40.0, dz: stock };
    hist.execute(&world, SetStock::new(&world, shape, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    hist.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let corners = |o: &[(f64, f64); 4]| o.map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).concat();
    let lines: String = outlines.iter().map(|o| format!("0\nLWPOLYLINE\n8\nr\n90\n4\n70\n1\n{}", corners(o))).collect();
    let dxf = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{lines}0\nENDSEC\n0\nEOF\n"
    );
    hist.execute(&world, ImportDxf::from_bytes(&world, None, "r.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf"));
    (world, hist)
}

/// `kind` with its seed's settings and the heights and links of this file.
/// `rows`: a Pocket cuts Zigzag and a 2D Adaptive Trochoidal; else Offset
/// rings and Spiral.
fn op(kind: OpType, link: Link, ask: Entry3D, rows: bool) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    let (OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, helix_radius, .. }
    | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, helix_radius, .. }
    | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, helix_radius, .. }) = &mut p
    else {
        unreachable!("a kind of the 2D Pocket family")
    };
    (*clearance_z, *retract_z) = (Height::fixed(CLEARANCE), Some(Height::fixed(RETRACT)));
    (*top_z, *bottom_z) = (Height::fixed(TOP), Height::fixed(1.0));
    (*stepdown, *stepover, *helix_radius, *entry) = (3.0, 2.4, 1.0, ask);
    (links.level, links.pass) = (link, link);
    links.approach.plunge_height = 2.0;
    if let OpParams::Pocket { strategy, .. } = &mut p {
        *strategy = if rows { PocketStrategy::Zigzag } else { PocketStrategy::OffsetRings };
    }
    if let OpParams::Adaptive2D { method, .. } = &mut p {
        *method = if rows { AdaptiveMethod::Trochoidal } else { AdaptiveMethod::Spiral };
    }
    p
}

fn create(world: &World, h: &mut History, p: OpParams) {
    let layer = SrcRef::Selection(vec![GeoSel { entity: "r".into(), feature: FeatureSel::SketchLayer("r".into()) }]);
    h.execute(world, CreateOperation::new(world, "P1", TOOL, layer, p).expect("create"));
}

/// A pattern folder with `P1` at `count` places.
fn folder(world: &World, h: &mut History, count: u32) {
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing: 60.0 };
    h.execute(world, CreatePatternFolder::new(world, &kind, PatternOrder::ByTool, &["P1".to_owned()]).expect("folder"));
}

/// What the operation has after Generate.
struct Made {
    moves: Vec<Move>,
    lifted: bool,
    /// The moves that the rapid law names.
    named: Vec<usize>,
    post: Result<(), String>,
}

fn generate(world: &World, h: &mut History) -> Made {
    h.execute(world, GenerateOperation::new(world, "P1").expect("generate"));
    read(world)
}

fn read(world: &World) -> Made {
    let e = model::find_by_name(world, "P1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    Made {
        moves: tp.path.moves.to_vec(),
        lifted: tp.path.notes.iter().any(|n| n == LIFTED_NOTE),
        named: tp.warnings.iter().filter_map(|w| if let Warning::RapidInStock { at } = *w { Some(at) } else { None }).collect(),
        post: posting::post_setup_unwritten(world).map(|_| ()),
    }
}

/// The plan of `p` in the same document: an operation of a pattern folder is never lifted.
fn plan(w: f64, d: f64, p: OpParams) -> Made {
    let (world, mut h) = world(w, d, STOCK);
    create(&world, &mut h, p);
    folder(&world, &mut h, 2);
    generate(&world, &mut h)
}

fn feeds(moves: &[Move]) -> Vec<Move> {
    moves.iter().filter(|m| m.kind != MoveKind::Rapid).cloned().collect()
}

fn low(moves: &[Move]) -> f64 {
    let across = |m: &&Move| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y);
    moves.iter().filter(across).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min)
}

/// The Trochoidal method over the stock: held on main for 6 rapids (the small rectangle) or 38.
fn loops() -> OpParams {
    op(OpType::Adaptive2D, Link::Retract, Entry3D::Ramp, true)
}

fn assert_lifted(m: &Made, plan: &Made, what: &str) {
    assert!(!plan.named.is_empty() && plan.post.is_err() && !plan.lifted, "{what}: the plan is held for a rapid in the stock");
    assert!(m.lifted && m.named.is_empty(), "{what}: lifted, with no rapid in the stock: {:?}", m.named);
    assert_eq!(m.post, Ok(()), "{what}");
    assert!(feeds(&m.moves) == feeds(&plan.moves), "{what}: the cuts are the cuts of the plan");
    assert!((low(&m.moves) - CLEARANCE).abs() < 1e-9, "{what}: a link crosses at Z {}", low(&m.moves));
}

fn assert_plan(m: &Made, plan: &Made, what: &str) {
    assert!(!m.lifted && m.moves == plan.moves, "{what}: the plan goes out as it is");
    assert_eq!(m.post, plan.post, "{what}");
}

#[test]
fn a_held_trochoidal_adaptive_posts_with_the_cuts_of_the_plan() {
    for (link, ask) in [(Link::Retract, Entry3D::Ramp), (Link::KeepDown, Entry3D::Helix)] {
        let p = || op(OpType::Adaptive2D, link, ask, true);
        let (world, mut h) = world(17.29, 9.16, STOCK);
        create(&world, &mut h, p());
        assert_lifted(&generate(&world, &mut h), &plan(17.29, 9.16, p()), &format!("{link:?}, {ask:?}"));
    }
}

/// The wall pass of a Zigzag pocket starts 0.014 mm beside the end of a row. Straight down to there is a rapid through that skin.
#[test]
fn a_zigzag_pocket_whose_link_comes_down_on_stock_keeps_the_plan_and_its_refusal() {
    let p = || op(OpType::Pocket, Link::Retract, Entry3D::Plunge, true);
    let (world, mut h) = world(17.29, 9.16, STOCK);
    create(&world, &mut h, p());
    let (m, plan) = (generate(&world, &mut h), plan(17.29, 9.16, p()));
    assert_plan(&m, &plan, "Zigzag");
    assert!(m.post.is_err_and(|e| e.contains("travels through stock")));
}

#[test]
fn a_program_that_posts_goes_out_unchanged() {
    for (kind, rows, stock) in [(OpType::Pocket, false, STOCK), (OpType::Offset2D, false, STOCK), (OpType::Adaptive2D, true, TOP)] {
        let (world, mut h) = world(24.0, 16.0, stock);
        create(&world, &mut h, op(kind, Link::Retract, Entry3D::Ramp, rows));
        let m = generate(&world, &mut h);
        assert_eq!((m.post, m.lifted), (Ok(()), false), "{kind:?}");
        assert!((low(&m.moves) - RETRACT).abs() < 1e-9, "{kind:?}: the links stay on the retract plane");
    }
}

/// A saved lifted program is current and posts. When it then goes into a folder it is Stale: nothing read its links at the copy.
/// Generate gives the plan.
#[test]
fn a_lifted_operation_in_a_pattern_folder_is_made_again_as_the_plan() {
    let (made, mut h) = world(17.29, 9.16, STOCK);
    create(&made, &mut h, loops());
    assert!(generate(&made, &mut h).lifted);
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("lifted.camproj");
    project::save(&made, &file).expect("save");
    let world = camcraft_app::world::new_world();
    project::load(&world, &file).expect("load");
    let e = model::find_by_name(&world, "P1").expect("op");
    assert_eq!((status_of(&world, &e), read(&world).post), (OpStatus::Ok, Ok(())));
    let mut h = History::default();
    folder(&world, &mut h, 2);
    assert_eq!(status_of(&world, &e), OpStatus::Stale);
    let why = stale_reason(&world, &e).expect("a reason");
    assert!(why.contains("a pattern folder now copies it"), "{why}");
    assert!(posting::post_setup_unwritten(&world).is_err(), "a Stale operation does not post");
    assert_plan(&generate(&world, &mut h), &plan(17.29, 9.16, loops()), "in the folder");
    assert_eq!(status_of(&world, &e), OpStatus::Ok);
}

/// A pattern folder that cuts at the place of the operation only copies nothing.
#[test]
fn a_pattern_folder_with_one_place_keeps_the_lifted_links() {
    let (world, mut h) = world(17.29, 9.16, STOCK);
    create(&world, &mut h, loops());
    assert!(generate(&world, &mut h).lifted);
    folder(&world, &mut h, 1);
    let e = model::find_by_name(&world, "P1").expect("op");
    assert_eq!((status_of(&world, &e), read(&world).post), (OpStatus::Ok, Ok(())));
    let again = generate(&world, &mut h);
    assert_eq!((again.lifted, again.post), (true, Ok(())));
    let (name, _) = pattern_folder::folders(&world).pop().expect("a folder");
    let kind = Some(PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 });
    h.execute(&world, EditPatternFolder::new(&world, &name, &PatternEdit { kind, ..PatternEdit::default() }).expect("two places"));
    assert_eq!(status_of(&world, &e), OpStatus::Stale);
    let mut enable = |copy: u32, on: bool| {
        h.execute(&world, SetPatternInstanceEnabled::new(&world, &name, copy, on).expect("copy"));
        status_of(&world, &e)
    };
    assert_eq!([enable(2, false), enable(2, true), enable(1, false)], [OpStatus::Ok, OpStatus::Stale, OpStatus::Stale]);
}

fn assert_not_lifted(world: &World, h: &mut History, what: &str) {
    let m = generate(world, h);
    assert!(!m.lifted && !m.named.is_empty() && m.post.is_err(), "{what}: lifted {}, named {:?}", m.lifted, m.named);
}

/// A clearance plane under the top of the stock block is no plane to cross on, also where a face ahead cut the block to Z 9. A
/// program for a mill-turn keeps the plan too.
#[test]
fn a_clearance_plane_in_the_stock_and_a_mill_turn_keep_the_plan() {
    for faced in [false, true] {
        let mut p = loops();
        let OpParams::Adaptive2D { clearance_z, .. } = &mut p else { unreachable!("an Adaptive") };
        *clearance_z = Height::fixed(9.5);
        let (low, mut h) = world(17.29, 9.16, STOCK);
        if faced {
            let mut face = seed_params(OpType::Face.ordinal());
            let OpParams::Face { cut_z, clearance_z, .. } = &mut face else { unreachable!("a Face") };
            (*cut_z, *clearance_z) = (Height::fixed(9.0), Height::fixed(CLEARANCE));
            h.execute(&low, CreateOperation::new(&low, "F", TOOL, SrcRef::Stock, face).expect("face"));
            h.execute(&low, GenerateOperation::new(&low, "F").expect("generate"));
        }
        create(&low, &mut h, p);
        assert_not_lifted(&low, &mut h, "clearance");
    }

    let (turn, mut h) = world(17.29, 9.16, STOCK);
    let machine = Machine { model: "mill-turn".into(), kind: Some("mill-turn".into()), ..Default::default() };
    h.execute(&turn, LoadMachine::new(&turn, "mt.mch".into(), Some(machine)).expect("machine"));
    create(&turn, &mut h, loops());
    assert_not_lifted(&turn, &mut h, "mill-turn");
}

/// The laws find nothing in the lifted path of this program, but a rapid of it comes down to Z 8 at (-7.110, -8.571). There 0.28 mm2
/// of the stock stand to Z 10, up to 0.5 mm inside the disc of the tool.
#[test]
fn a_way_down_that_only_the_whole_disc_shows_closed_keeps_the_plan() {
    let mut p = op(OpType::Pocket, Link::KeepDown, Entry3D::Plunge, false);
    let OpParams::Pocket { stepover, bottom_z, links, .. } = &mut p else { unreachable!("a Pocket") };
    (*stepover, *bottom_z, links.pass) = (1.3, Height::fixed(4.0), Link::Retract);
    let island = rectangle(7.0, 7.0, 0.0).map(|(x, y)| (x - 0.8, y - 2.4));
    let (world, mut h) = drawn(&[rectangle(23.7, 24.9, 0.0), island], STOCK);
    create(&world, &mut h, p);
    assert_not_lifted(&world, &mut h, "a closed way down");
}

/// The distance of `p` from the axis of the tool on the chord `a`-`b`, in XY.
fn off_axis((a, b): (Point3, Point3), p: (f64, f64)) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = ((p.0 - a.x) * dx + (p.1 - a.y) * dy) / (dx * dx + dy * dy).max(1e-12);
    let t = t.clamp(0.0, 1.0);
    (p.0 - a.x - t * dx).hypot(p.1 - a.y - t * dy)
}

/// Move 49 of the plan crosses at Z 8. The stock stands at `SLIVER` then: no cut before it came nearer than 0.01 mm to it. The posted
/// program must not have that link, whether the rapid law names it or not: a law that reads the disc of the tool at points can miss it.
#[test]
fn a_link_through_a_sliver_is_lifted_with_the_others() {
    const SLIVER: (f64, f64) = (-2.067_848, 6.388_768);
    const LINK: usize = 49;
    let mut p = loops();
    let OpParams::Adaptive2D { optimal_load, .. } = &mut p else { unreachable!("an Adaptive") };
    *optimal_load = 0.35;
    let made = |in_folder: bool| {
        let (world, mut h) = drawn(&[rectangle(15.0, 13.5, 0.3)], STOCK);
        create(&world, &mut h, p.clone());
        if in_folder {
            folder(&world, &mut h, 2);
        }
        generate(&world, &mut h)
    };
    let (lifted, plan) = (made(false), made(true));
    let link = &plan.moves[LINK];
    assert!(link.kind == MoveKind::Rapid && link.from.z == RETRACT && link.to.z == RETRACT, "{link:?}");
    assert!(off_axis((link.from, link.to), SLIVER) < 2.99, "the tool goes through the sliver");
    let near = |s: &(Point3, Point3)| s.0.z.min(s.1.z) <= RETRACT && off_axis(*s, SLIVER) < 3.01;
    let cut = plan.moves[..LINK].iter().filter(|m| m.kind != MoveKind::Rapid).any(|m| m.segments3(0.001).iter().any(near));
    assert!(!cut, "the sliver stands");
    assert_lifted(&lifted, &plan, "turned");
}

#[path = "lift_around.rs"]
mod around;
