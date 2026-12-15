//! #1446: rest machining on the 2D Adaptive operation. A 60 x 40 pocket
//! with 3 mm corners, roughed by a 12 mm end mill; the 2D Adaptive with a
//! 4 mm end mill and rest machining on reads the stock that the roughing
//! pass leaves and cuts only that. Read against an independent simulation
//! of the roughing pass: the rest material is cut, and no plunge goes down
//! a column that the roughing pass left standing under the cutter. What
//! cannot be proved is refused by name: an entered previous tool, a
//! roughing pass that stops above the floor, an earlier operation with no
//! current toolpath, a tilt, the Trochoidal method, arc turns. The group is an undoable edit, a project-file key and an MCP
//! parameter.
//!
//! Gate map (#1446): covers app::operation (rest_op, the Adaptive2D arm
//! of generate, job's previous-operations stock, params' 0xD9 stamp
//! byte), app::project (params, params_impl, rest_dto), app::mcp
//! (edit_operation).
//!
//! Provenance: our own fixtures (pocket_support's block with a pocket);
//! no other CAM product's code, text or output consulted.

mod common;
mod pocket_support;
#[path = "rest_adaptive_op/followups.rs"]
mod followups;
#[path = "rest_adaptive_op/refusals_and_roundtrip.rs"]
mod refusals_and_roundtrip;
#[path = "rest_adaptive_op/sources_across_setups.rs"]
mod sources_across_setups;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{AdaptiveMethod, AdaptiveTrochParams, CornerRelief, PocketStrategy, RestParams, RestSource};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef, Tilt};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::Columns;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, recognize};
use flecs_ecs::prelude::*;
use pocket_support::{block_with_pocket, rounded_rect};

const BIG: &str = "EM-1200-2FL";
const SMALL: &str = "EM-0400-2FL";
const TOP: f64 = 20.0;
const FLOOR: f64 = 16.0;
const A: f64 = 30.0;
const B: f64 = 20.0;
const CORNER: f64 = 3.0;

fn part() -> camcraft_app::geometry::Mesh {
    block_with_pocket(40.0, 30.0, &rounded_rect(A, B, CORNER, 16), FLOOR, TOP)
}

fn from_ops() -> RestParams {
    RestParams {
        source: RestSource::PreviousOperations,
        previous_tool_diameter: 0.0,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    }
}

fn rough(bottom: f64) -> OpParams {
    OpParams::Pocket { floor_stock: 0.0,
        rest: None,
        blend_radius: None,
        links: Links::PLANAR,
        stepover: 5.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: Some(Height::fixed(TOP + 2.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(bottom),
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        corner_relief: Default::default(),
        pass_start: Default::default(),
        tilt: None,
        picks: Default::default(),
    }
}

fn adaptive(rest: Option<RestParams>) -> OpParams {
    adaptive_with(rest, AdaptiveMethod::Spiral, false, Default::default(), None)
}

fn adaptive_with(
    rest: Option<RestParams>,
    method: AdaptiveMethod,
    blend_turns: bool,
    corner_relief: CornerRelief,
    tilt: Option<Tilt>,
) -> OpParams {
    OpParams::Adaptive2D {
        rest,
        blend_radius: None,
        blend_turns,
        links: Links::PLANAR,
        stepover: 1.5,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(TOP + 10.0),
        retract_z: Some(Height::fixed(TOP + 2.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        method,
        troch: AdaptiveTrochParams::default(),
        corner_relief,
        pass_start: Default::default(),
        tilt,
        picks: Default::default(),
    }
}

/// The part, its stock, both tools; R1 roughs with the 12 mm tool down to
/// `rough_bottom`, A2 is the 4 mm 2D Adaptive with rest machining on.
/// Nothing is generated.
fn job(rough_bottom: f64) -> (World, History, SrcRef) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    for name in [BIG, SMALL] {
        let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    let p = recognize::pockets_of(&world, "part").expect("recognised").into_iter().next().expect("the pocket");
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(p.floor) }]);
    h.execute(&world, CreateOperation::new(&world, "R1", BIG, src.clone(), rough(rough_bottom)).expect("rough"));
    h.execute(&world, CreateOperation::new(&world, "A2", SMALL, src.clone(), adaptive(Some(from_ops()))).expect("rest"));
    (world, h, src)
}

fn generate(world: &World, h: &mut History, name: &str) -> Toolpath {
    h.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}")));
    let e = model::find_by_name(world, name).expect("op");
    let c = model::toolpath_of(world, &e).unwrap_or_else(|| panic!("{name} generated no path"));
    let bad: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(bad.is_empty(), "{name}: {bad:?}");
    c.path.clone()
}

fn refused(world: &World, name: &str) -> String {
    match GenerateOperation::new(world, name) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("{name} generated, a refusal was expected"),
    }
}

fn edit_refused(world: &World, p: OpParams) -> String {
    match EditOperationParams::new(world, "A2", p) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("the edit was accepted, a refusal was expected"),
    }
}

fn rest_of(world: &World, name: &str) -> Option<RestParams> {
    let e = model::find_by_name(world, name).expect("op");
    match model::operation_of(world, &e).expect("operation").params {
        OpParams::Adaptive2D { rest, .. } => rest,
        other => panic!("not a 2D Adaptive: {other:?}"),
    }
}

/// Signed distance into the pocket (positive inside).
fn depth_in(p: Point2) -> f64 {
    let qx = p.x.abs() - (A - CORNER);
    let qy = p.y.abs() - (B - CORNER);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    CORNER - outside - qx.max(qy).min(0.0)
}

fn feed_len(p: &Toolpath) -> f64 {
    p.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y)).sum()
}

/// The columns at least `margin` inside the pocket that stand above the floor.
fn standing(cols: &Columns<'_>, margin: f64) -> Vec<Point2> {
    let mut out = Vec::new();
    for iy in 0..cols.ny() {
        for ix in 0..cols.nx() {
            let c = cols.center(ix, iy);
            if depth_in(c) > margin && cols.top_at(ix, iy) > FLOOR + 1e-6 {
                out.push(c);
            }
        }
    }
    out
}

/// The highest column top under a disc of radius `rad` at `q`.
fn top_under(cols: &Columns<'_>, q: Point2, rad: f64) -> f64 {
    let mut top = f64::NEG_INFINITY;
    for iy in 0..cols.ny() {
        for ix in 0..cols.nx() {
            let c = cols.center(ix, iy);
            if (c.x - q.x).hypot(c.y - q.y) <= rad {
                top = top.max(cols.top_at(ix, iy));
            }
        }
    }
    top
}

#[test]
fn the_rest_adaptive_pass_cuts_what_the_simulated_roughing_pass_left() {
    let (world, mut h, _) = job(FLOOR);
    let r = generate(&world, &mut h, "R1");
    let p = generate(&world, &mut h, "A2");
    assert!(
        p.notes.iter().any(|n| n.contains("reads the stock that the previous operations leave")),
        "the path says where its rest area comes from: {:?}",
        p.notes
    );
    // The independent reading: the stock grid, cut by the roughing pass.
    let mut stock = camcraft_app::stock_sim::stock_grid(&world, None, 2.0).expect("the stock grid");
    for m in &r.moves {
        stock.subtract(m, 6.0, 0.005);
    }
    let cell = stock.cell;
    let left = standing(&Columns::of_grid(&stock), 3.0 * cell).len();
    assert!(left > 0, "the 12 mm tool leaves the 3 mm corners");
    // No plunge goes down a column that the roughing pass left standing
    // under the whole cutter (this operation's own cuts are not credited).
    {
        let cols = Columns::of_grid(&stock);
        let mut plunges = 0;
        for m in p.moves.iter().filter(|m| m.kind == MoveKind::Plunge) {
            plunges += 1;
            let under = top_under(&cols, Point2::new(m.to.x, m.to.y), 2.0);
            assert!(under <= m.to.z + 0.01, "a plunge to Z{} over stock standing to Z{under} under the cutter", m.to.z);
        }
        assert!(plunges > 0, "the rest pass enters by plunges");
        // No rapid below the top of the stock, but a straight lift.
        for m in p.moves.iter().filter(|m| m.kind == MoveKind::Rapid) {
            let lift = m.from.x == m.to.x && m.from.y == m.to.y && m.to.z > m.from.z;
            assert!(lift || m.from.z.min(m.to.z) >= TOP - 1e-9, "a rapid below the top of the stock: {m:?}");
        }
    }
    for m in &p.moves {
        stock.subtract(m, 2.0, 0.005);
    }
    let still = standing(&Columns::of_grid(&stock), 3.0 * cell);
    assert!(still.is_empty(), "{} of {left} standing column(s) were not cut, first {:?}", still.len(), still.first());
    // It is a rest pass: every feed stays at a corner of the pocket.
    for m in p.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let (dx, dy) = (A - m.to.x.abs(), B - m.to.y.abs());
        assert!(dx < 14.0 && dy < 14.0, "a feed at ({}, {}) is outside the corners", m.to.x, m.to.y);
    }
    assert!(feed_len(&p) > 0.0);
}

/// #1446 / #3355: the rest pass keeps its own order of the rest areas.
/// A pass start other than Auto does not change its moves, and the path
/// names the choice as not used (the Pocket's rule, #3354).
#[test]
fn a_pass_start_beside_rest_machining_is_named_as_not_used() {
    use camcraft_app::machining2d::{PASS_START_REST_NOTE, PassStart};
    let (world, mut h, _) = job(FLOOR);
    generate(&world, &mut h, "R1");
    let auto = generate(&world, &mut h, "A2");
    assert!(!auto.notes.iter().any(|n| n == PASS_START_REST_NOTE), "Auto has no note: {:?}", auto.notes);
    for side in [PassStart::Inside, PassStart::Outside] {
        let mut p = adaptive(Some(from_ops()));
        if let OpParams::Adaptive2D { pass_start, .. } = &mut p {
            *pass_start = side;
        }
        h.execute(&world, EditOperationParams::new(&world, "A2", p).unwrap_or_else(|e| panic!("{side:?}: {e}")));
        let got = generate(&world, &mut h, "A2");
        assert!(got.notes.iter().any(|n| n == PASS_START_REST_NOTE), "{side:?}: the rest note: {:?}", got.notes);
        assert_eq!(got.moves.len(), auto.moves.len(), "{side:?}: the rest pass keeps its own moves");
    }
}

#[test]
fn a_stock_that_does_not_prove_an_entry_is_refused_by_name() {
    // The roughing pass stops at Z18: the floor at Z16 stands whole, so
    // no plunge is proved clear there. The whole pocket is not guessed.
    let (world, mut h, _) = job(18.0);
    let why = refused(&world, "A2");
    assert!(why.contains("operation 'R1' ahead has no toolpath"), "{why}");
    generate(&world, &mut h, "R1");
    let why = refused(&world, "A2");
    assert!(why.contains("rest Adaptive has no entry with proved clearance"), "{why}");
    // Stale: the roughing pass was edited and not generated again.
    h.execute(&world, EditOperationParams::new(&world, "R1", rough(FLOOR)).expect("edit"));
    assert_eq!(operation::status_of(&world, &model::find_by_name(&world, "R1").expect("op")), OpStatus::Stale);
    let why = refused(&world, "A2");
    assert!(why.contains("the toolpath of operation 'R1' ahead is stale"), "{why}");
}
