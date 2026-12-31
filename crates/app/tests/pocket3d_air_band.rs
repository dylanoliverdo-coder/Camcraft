//! Issue #1950: the whole-model Adaptive 3D Pocket reaches 2r past the
//! stock side, so its stock ring is cut from the air. Steel that stands
//! in that air band (a clamp, a vise jaw) is in the cutter's reach now:
//! the post gate must name the strike and block the post, never pass it.
//!
//! A tool that is not centre-cutting (an indexable face mill) takes the
//! same air entry: on the Adaptive plan, and on rings (Offset rings,
//! Waterline) started Outside, which then reach the same band. The band
//! is widened by the stock to leave, so the start ring's disc still
//! stands clear of the stock when a leave is asked.
//!
//! Gate map (#1950): covers app::operation (generate's Pocket3D arm,
//! open_side), app::fixture_struck, app::posting, motion::machining3d
//! (hsm, ladder, descent, reentry).

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, TagFixture};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{PassStart, PocketStrategy};
use camcraft_app::cl::MoveKind;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::path_picks::PathPick;
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

#[path = "pocket3d_air_band/open_side.rs"]
mod open_side;

const TOOL: &str = "EM-1000-4FL";
const R: f64 = 5.0;
/// The part's top and the stock's top: the 6 mm between is the cut.
const TOP: f64 = 20.0;
const STOCK_TOP: f64 = 26.0;
/// The stock's half side: the stock is the part's footprint.
const HALF: f64 = 15.0;

/// A 30 mm block under a 30 mm stock and a 10 mm end mill.
fn world_with_part() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-HALF, -HALF, 0.0), Point3::new(HALF, HALF, TOP))));
    let stock = StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    (world, h)
}

/// A steel block that stands from the floor to over the stock top, its
/// near face `gap` past the stock's +X side, tagged as a fixture.
fn add_steel(world: &World, h: &mut History, gap: f64) {
    let x0 = HALF + gap;
    let steel = cube(Point3::new(x0, -5.0, 0.0), Point3::new(x0 + 3.0, 5.0, STOCK_TOP + 4.0));
    h.execute(world, ImportModel::from_mesh("clamp", steel));
    h.execute(world, TagFixture::new(world, "clamp", None).expect("tag the steel"));
}

fn pocket3d(strategy: PocketStrategy, entry: Entry3D) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(STOCK_TOP + 20.0),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(TOP),
        stepdown: 3.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

fn generate(world: &World, h: &mut History, strategy: PocketStrategy, entry: Entry3D) -> Result<(), String> {
    let src = SrcRef::Entity("part".into());
    h.execute(world, CreateOperation::new(world, "Rough", TOOL, src, pocket3d(strategy, entry)).expect("op"));
    let g = GenerateOperation::new(world, "Rough").map_err(|e| e.to_string())?;
    h.execute(world, g);
    Ok(())
}

const GAP: f64 = R + 1.0;

/// The second line: the steel's near face is r + 1 mm past the stock
/// side, and it is put there AFTER generation (a clamp slid in later).
/// The Adaptive air band puts the centre up to r past the side, so its
/// disc enters the steel. The post gate must name the strike, never
/// pass it.
#[test]
fn a_clamp_in_the_air_band_blocks_the_post() {
    let (world, mut h) = world_with_part();
    generate(&world, &mut h, PocketStrategy::Adaptive, Entry3D::Plunge).expect("no steel yet: the op generates");
    add_steel(&world, &mut h, GAP);
    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.contains("strikes a fixture")),
        "the Adaptive air band reaches the steel {GAP} mm past the stock, so the post is blocked: {problems:?}"
    );

    // The contrast: the old band never reaches that far, so the same
    // steel beside an Offset rings pocket is clear.
    let (world, mut h) = world_with_part();
    add_steel(&world, &mut h, GAP);
    generate(&world, &mut h, PocketStrategy::OffsetRings, Entry3D::Plunge).expect("rings generate");
    let problems = posting::verification_gate(&world);
    assert!(
        !problems.iter().any(|p| p.contains("strikes a fixture")),
        "the old band stays clear of the steel: {problems:?}"
    );
}

/// The first line (round D): steel that stands in the air band when the
/// op is generated refuses the op by name, with what the user can do.
#[test]
fn a_clamp_in_the_air_band_refuses_the_adaptive_op_by_name() {
    let (world, mut h) = world_with_part();
    add_steel(&world, &mut h, GAP);
    let why = generate(&world, &mut h, PocketStrategy::Adaptive, Entry3D::Plunge).expect_err("the steel in the band refuses the op");
    assert!(why.contains(camcraft_app::operation::AIR_BAND_FIXTURE), "{why}");
    assert!(why.contains("'clamp'") && why.contains("Offset rings"), "{why}");
    // Steel out past the band does not refuse it.
    let (world, mut h) = world_with_part();
    add_steel(&world, &mut h, 2.0 * R + 2.0);
    generate(&world, &mut h, PocketStrategy::Adaptive, Entry3D::Plunge).expect("steel past the band is clear");
    let problems = posting::verification_gate(&world);
    assert!(!problems.iter().any(|p| p.contains("strikes a fixture")), "{problems:?}");
}

/// Round D: the air plan enters each level by a plunge in the air at the
/// start of its first pass - the tool's disc clear of the stock - and
/// never bores a helix into the stock, though Helix is the asked entry.
#[test]
fn the_air_plan_enters_by_a_plunge_outside_the_stock() {
    let (world, mut h) = world_with_part();
    generate(&world, &mut h, PocketStrategy::Adaptive, Entry3D::Helix).expect("generate");
    let e = model::find_by_name(&world, "Rough").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    let path = &tp.path;
    assert!(path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{:?}", path.notes);
    // Every move that goes down into the cut (below the stock top) at a
    // level's entry is an axial plunge whose disc is clear of the stock.
    let out = |x: f64, y: f64| {
        let (dx, dy) = ((x.abs() - HALF).max(0.0), (y.abs() - HALF).max(0.0));
        dx.hypot(dy) >= R
    };
    let first = path.moves.iter().position(|m| m.to.z < STOCK_TOP - 1e-6).expect("the path cuts");
    let m = &path.moves[first];
    assert_eq!(m.kind, MoveKind::Plunge, "the first move into the cut is a plunge: {m:?}");
    assert!(m.from.x == m.to.x && m.from.y == m.to.y && m.arc.is_none(), "axial: {m:?}");
    assert!(out(m.to.x, m.to.y), "the plunge at ({:.3}, {:.3}) is clear of the stock", m.to.x, m.to.y);
    let warns: Vec<String> = tp.warnings.iter().map(|w| format!("{w:?}")).collect();
    assert!(warns.is_empty(), "{warns:?}");
}

/// Round D: a non-Adaptive whole-model pocket keeps the old band - its
/// cutter centre stays on the stock side of the stock outline.
#[test]
fn a_non_adaptive_whole_model_keeps_the_old_band() {
    let (world, mut h) = world_with_part();
    generate(&world, &mut h, PocketStrategy::OffsetRings, Entry3D::Plunge).expect("generate");
    let e = model::find_by_name(&world, "Rough").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    let reach = tp.path.moves.iter().filter(|m| m.to.z < STOCK_TOP).map(|m| m.to.x.abs().max(m.to.y.abs())).fold(0.0_f64, f64::max);
    assert!(reach > 0.0 && reach <= HALF, "the centre reaches {reach:.3}, the stock side is at {HALF}");
}

/// The suite's end mill again as "FM", marked not centre-cutting: an
/// indexable face mill, which may not plunge or ramp into the stock.
const FM: &str = "FM";

fn add_face_mill(world: &World, h: &mut History) {
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(world, AddTool::new(world, FM, Tool { center_cutting: false, ..t }).expect("tool"));
}

fn rough(strategy: PocketStrategy, entry: Entry3D, start: PassStart, leave: f64) -> OpParams {
    let mut p = pocket3d(strategy, entry);
    if let OpParams::Pocket3D { pass_start, stock_to_leave, .. } = &mut p {
        (*pass_start, *stock_to_leave) = (start, leave);
    }
    p
}

/// The op's path and its warnings, or the refusal.
fn generated(world: &World, h: &mut History, tool: &str, params: OpParams) -> Result<(camcraft_app::cl::Toolpath, Vec<String>), String> {
    h.execute(world, CreateOperation::new(world, "Rough", tool, SrcRef::Entity("part".into()), params).expect("op"));
    let g = GenerateOperation::new(world, "Rough").map_err(|e| e.to_string())?;
    h.execute(world, g);
    let e = model::find_by_name(world, "Rough").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    Ok((tp.path.clone(), tp.warnings.iter().map(|w| format!("{w:?}")).collect()))
}

/// Is the disc of radius `R` about `(x, y)` clear of the stock square?
fn clear_of_stock(x: f64, y: f64) -> bool {
    let (dx, dy) = ((x.abs() - HALF).max(0.0), (y.abs() - HALF).max(0.0));
    dx.hypot(dy) >= R
}

/// Every move that goes down under the stock top - the rapid to the
/// plunge height and the plunge - is axial, and its disc is clear of the
/// stock: nothing goes down onto the stock or ramps into it. Returns how
/// many plunges there are.
fn descents_all_in_air(path: &camcraft_app::cl::Toolpath, what: &str) -> usize {
    let down: Vec<_> = path.moves.iter().filter(|m| m.to.z < STOCK_TOP - 1e-6 && m.to.z < m.from.z - 1e-6).collect();
    for m in &down {
        assert!(m.from.x == m.to.x && m.from.y == m.to.y && m.arc.is_none(), "{what}: a descent under the stock top that is not axial: {m:?}");
        assert!(clear_of_stock(m.to.x, m.to.y), "{what}: the descent at ({:.3}, {:.3}) to Z {:.3} is over the stock: {m:?}", m.to.x, m.to.y, m.to.z);
    }
    down.iter().filter(|m| m.kind == MoveKind::Plunge).count()
}

fn no_solid_entry(notes: &[String], what: &str) {
    for n in notes {
        assert!(!n.contains("may not plunge into solid") && !n.starts_with(camcraft_motion::approach::CENTER_CUT_REFUSAL), "{what}: {n}");
    }
}

/// A face mill on rings started Outside enters every level by a plunge in
/// the air past the stock edge - whatever entry is asked - with stock to
/// leave on the part, and the post is not held.
#[test]
fn a_face_mill_on_rings_started_outside_enters_every_level_from_the_air() {
    for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
        for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
            let what = format!("{strategy:?} {entry:?}");
            let (world, mut h) = world_with_part();
            add_face_mill(&world, &mut h);
            let (path, warns) = generated(&world, &mut h, FM, rough(strategy, entry, PassStart::Outside, 0.3))
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!(path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{what}: {:?}", path.notes);
            no_solid_entry(&path.notes, &what);
            assert!(descents_all_in_air(&path, &what) >= 2, "{what}: one entry per level, two levels");
            assert!(warns.is_empty(), "{what}: {warns:?}");
        }
    }
}

/// The scope: a centre-cutting tool on rings started Outside keeps the
/// old band - its centre stays on the stock side of the outline.
#[test]
fn a_centre_cutting_tool_on_rings_started_outside_keeps_the_old_band() {
    let (world, mut h) = world_with_part();
    let (path, _) = generated(&world, &mut h, TOOL, rough(PocketStrategy::OffsetRings, Entry3D::Plunge, PassStart::Outside, 0.3)).expect("generate");
    let reach = path.moves.iter().filter(|m| m.to.z < STOCK_TOP).map(|m| m.to.x.abs().max(m.to.y.abs())).fold(0.0_f64, f64::max);
    assert!(reach > 0.0 && reach <= HALF, "the centre reaches {reach:.3}, the stock side is at {HALF}");
    assert!(!path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{:?}", path.notes);
}

/// The Adaptive air plan with stock to leave: the band is widened by the
/// leave, so the level is still entered from the air.
#[test]
fn the_adaptive_air_plan_holds_with_stock_to_leave() {
    let (world, mut h) = world_with_part();
    let (path, _) = generated(&world, &mut h, TOOL, rough(PocketStrategy::Adaptive, Entry3D::Helix, PassStart::Auto, 0.3)).expect("generate");
    assert!(path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{:?}", path.notes);
    let first = path.moves.iter().find(|m| m.to.z < STOCK_TOP - 1e-6).expect("the path cuts");
    assert_eq!(first.kind, MoveKind::Plunge, "{first:?}");
    assert!(clear_of_stock(first.to.x, first.to.y), "the plunge at ({:.3}, {:.3}) is clear of the stock", first.to.x, first.to.y);
}

/// A face mill takes the Adaptive air entry too: a plunge in the air,
/// not the ramp its own entry law would cut into the stock.
#[test]
fn a_face_mill_takes_the_adaptive_air_entry() {
    let (world, mut h) = world_with_part();
    add_face_mill(&world, &mut h);
    let (path, _) = generated(&world, &mut h, FM, rough(PocketStrategy::Adaptive, Entry3D::Ramp, PassStart::Auto, 0.0)).expect("generate");
    assert!(path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{:?}", path.notes);
    no_solid_entry(&path.notes, "Adaptive");
    let first = path.moves.iter().find(|m| m.to.z < STOCK_TOP - 1e-6).expect("the path cuts");
    assert_eq!(first.kind, MoveKind::Plunge, "{first:?}");
    assert!(clear_of_stock(first.to.x, first.to.y), "the plunge at ({:.3}, {:.3}) is clear of the stock", first.to.x, first.to.y);
}

/// #5173 review: a start pick seats each level's start off the plan's air
/// point. Here the setup's other part keeps the band off the stock's +X
/// side, and the pick at (10.7, 0) puts the start 4.3 mm inside the stock
/// side. The face mill may not plunge there: it helixes in, and the note
/// does not say the level is entered from the air.
#[test]
fn a_start_pick_in_the_stock_takes_no_air_entry() {
    for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
        let what = format!("{strategy:?}");
        let (world, mut h) = world_with_part();
        add_face_mill(&world, &mut h);
        h.execute(&world, ImportModel::from_mesh("neighbour", cube(Point3::new(16.0, -4.0, 0.0), Point3::new(30.0, 4.0, 40.0))));
        let mut p = rough(strategy, Entry3D::Plunge, PassStart::Outside, 0.3);
        if let OpParams::Pocket3D { picks, .. } = &mut p {
            picks.start = vec![PathPick::xy(Point2::new(10.7, 0.0))];
        }
        let (path, _) = generated(&world, &mut h, FM, p).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(!path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{what}: {:?}", path.notes);
        let plunges: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z < STOCK_TOP - 1e-6).collect();
        for m in &plunges {
            assert!(clear_of_stock(m.to.x, m.to.y), "{what}: a plunge into the stock at ({:.3}, {:.3}): {m:?}", m.to.x, m.to.y);
        }
    }
}

/// #5173 review: the band is widened by the stock to leave for the plan,
/// but the cutter reaches only 2 radii past the stock side. Steel put
/// 0.15 mm past that reach before generation does not refuse a rings op
/// with a leave; steel in the reach refuses it with a remedy for rings.
#[test]
fn a_clamp_past_the_reach_does_not_refuse_a_rings_op_with_a_leave() {
    let (world, mut h) = world_with_part();
    add_face_mill(&world, &mut h);
    add_steel(&world, &mut h, 2.0 * R + 0.15);
    let op = rough(PocketStrategy::OffsetRings, Entry3D::Plunge, PassStart::Outside, 0.3);
    let (path, warns) = generated(&world, &mut h, FM, op).expect("steel past the reach does not refuse the op");
    assert!(path.notes.iter().any(|n| n == camcraft_app::machining3d::AIR_ENTRY), "{:?}", path.notes);
    assert!(warns.is_empty(), "{warns:?}");
    let problems = posting::verification_gate(&world);
    assert!(!problems.iter().any(|p| p.contains("strikes a fixture")), "{problems:?}");

    let (world, mut h) = world_with_part();
    add_face_mill(&world, &mut h);
    add_steel(&world, &mut h, GAP);
    let op = rough(PocketStrategy::OffsetRings, Entry3D::Plunge, PassStart::Outside, 0.3);
    let why = generated(&world, &mut h, FM, op).expect_err("steel in the reach refuses the op");
    assert!(why.contains(camcraft_app::operation::AIR_BAND_FIXTURE) && why.contains("'clamp'"), "{why}");
    assert!(why.contains("centre-cutting tool") && !why.contains("Adaptive"), "{why}");
}
