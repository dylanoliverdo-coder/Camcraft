//! The program ahead of an operation in a TURNED carried setup is read
//! from the carried-body cache (#321), not swept again from the origin
//! block on every generation. A 60 x 60 x 16 plate faced and contoured in
//! Setup1, stood on its edge in Setup2 with "what Setup1 leaves behind"
//! as its stock, contoured there in levels; regenerating Setup2's contour
//! with nothing upstream changed must not sweep Setup1's cuts through the
//! turn again.
//! Provenance: our own fixtures (setup_carry_side.rs's faced plate) over
//! plain re-clamp practice; no vendor material consulted.
//!
//! Gate map: covers app::rest (prior_plan, PriorPlan::simulate,
//! carried_prior_sweeps), app::rest::carried_cache (body, computes) on a
//! turned chain, app::operation::top_stock (the 2D ladder's prior read).
//! Lane shape (M4.4): all tests here run in seconds.

use std::time::Instant;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation,
    History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::rest::{self, carried_body_computes, carried_prior_sweeps};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::parts_facets_in;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::Dexel;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(cut_z + 30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn contour(top: f64, bottom: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(top + 30.0),
        retract_z: Height::fixed(top + 5.0),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn generate(world: &World, h: &mut History, name: &str) {
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// Setup1 faces the plate to 16 and contours it to `c1_bottom` in a
/// `stock_w` x `stock_w` x 20 block; Setup2 turns the parts by `deg` and
/// contours the part's new top 6 mm down in levels (`Contour2`, generated
/// once). Returns the world, history, tool radius, and Setup2's top Z.
fn document_with(stock_w: f64, c1_bottom: f64, deg: [f64; 3]) -> (World, History, f64, f64) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: stock_w, dy: stock_w, dz: 20.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    let tool_r = tool.diameter / 2.0;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(16.0)).expect("create"));
    generate(&world, &mut h, "Face1");
    let c1 = CreateOperation::new(&world, "Contour1", TOOL, SrcRef::Entity("part".into()), contour(16.0, c1_bottom)).expect("create");
    h.execute(&world, c1);
    generate(&world, &mut h, "Contour1");
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", deg).expect("turn"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    let top = parts_facets_in(&world, Some("Setup2")).iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    let c2 = CreateOperation::new(&world, "Contour2", TOOL, SrcRef::Entity("part".into()), contour(top, top - 6.0)).expect("create");
    h.execute(&world, c2);
    generate(&world, &mut h, "Contour2");
    (world, h, tool_r, top)
}

fn document(deg: [f64; 3]) -> (World, History) {
    let (world, h, _, _) = document_with(66.0, 4.0, deg);
    (world, h)
}

fn prior_grid(world: &World, op: &str, tool_r: f64) -> Dexel {
    rest::prior_plan(world, op, Some("Setup2"), tool_r)
        .expect("prior plan")
        .expect("crossing prior")
        .simulate()
        .expect("prior grid")
}

fn regenerate_reads_the_cache(deg: [f64; 3]) {
    let (world, mut h) = document(deg);
    let (b0, s0) = (carried_body_computes(), carried_prior_sweeps());
    let t = Instant::now();
    generate(&world, &mut h, "Contour2");
    generate(&world, &mut h, "Contour2");
    let took = t.elapsed();
    eprintln!("turn {deg:?}: two regenerates {took:?}; carried bodies computed {}, priors swept from the origin block {}",
        carried_body_computes() - b0, carried_prior_sweeps() - s0);
    assert_eq!(carried_body_computes(), b0, "a regenerate with nothing upstream changed computed a carried body");
    assert_eq!(
        carried_prior_sweeps(),
        s0,
        "a regenerate with nothing upstream changed swept Setup1's cuts through the turn {deg:?} again ({took:?} for two)"
    );
}

#[test]
fn a_side_on_carry_is_read_from_the_cache_on_a_regenerate() {
    regenerate_reads_the_cache([-90.0, 0.0, 0.0]);
}

#[test]
fn a_two_axis_turn_carry_is_read_from_the_cache_on_a_regenerate() {
    regenerate_reads_the_cache([-90.0, 0.0, 90.0]);
}

#[test]
fn a_flip_carry_is_read_from_the_cache_on_a_regenerate() {
    regenerate_reads_the_cache([180.0, 0.0, 0.0]);
}

/// The cache is never served stale: after a cache hit, editing an earlier
/// setup's cut (`Contour1`) or the consumer setup's own predecessor (`Contour2`)
/// moves the key, sweeps once, differs from the prior before the edit, and
/// matches a prior swept in a fresh world.
#[test]
fn an_upstream_edit_sweeps_the_prior_again_once() {
    let (world, mut h, tool_r, top) = document_with(66.0, 4.0, [-90.0, 0.0, 0.0]);
    let s0 = carried_prior_sweeps();
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s0, "initial regenerate did not read the cache");
    let before = prior_grid(&world, "Contour2", tool_r);

    // 1. Predecessor in Setup1 changes depth (16..4 -> 16..12).
    h.execute(&world, EditOperationParams::new(&world, "Contour1", contour(16.0, 12.0)).expect("edit Contour1"));
    generate(&world, &mut h, "Contour1");
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s0 + 1, "an edit to a Setup1 cut served the cached prior");
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s0 + 1, "the prior swept after the edit was not kept");
    let after_c1 = prior_grid(&world, "Contour2", tool_r);
    assert_ne!(after_c1, before, "editing Setup1's Contour1 served the pre-edit prior grid");
    let (fresh_c1, _, _, _) = document_with(66.0, 12.0, [-90.0, 0.0, 0.0]);
    assert_eq!(after_c1, prior_grid(&fresh_c1, "Contour2", tool_r), "edited prior differs from a fresh world");

    // 2. Consumer setup's own operation ahead (`Contour2` ahead of `Contour3`).
    let c3 = CreateOperation::new(&world, "Contour3", TOOL, SrcRef::Entity("part".into()), contour(top, top - 4.0)).expect("create Contour3");
    h.execute(&world, c3);
    generate(&world, &mut h, "Contour3");
    let s1 = carried_prior_sweeps();
    generate(&world, &mut h, "Contour3");
    assert_eq!(carried_prior_sweeps(), s1, "Contour3 regenerate did not read the cache");
    let c3_before = prior_grid(&world, "Contour3", tool_r);

    h.execute(&world, EditOperationParams::new(&world, "Contour2", contour(top, top - 10.0)).expect("edit Contour2"));
    generate(&world, &mut h, "Contour2");
    let s2 = carried_prior_sweeps();
    generate(&world, &mut h, "Contour3");
    assert_eq!(carried_prior_sweeps(), s2 + 1, "an edit to Setup2's own Contour2 served Contour3 a stale prior");
    generate(&world, &mut h, "Contour3");
    assert_eq!(carried_prior_sweeps(), s2 + 1, "Contour3's prior swept after editing Contour2 was not kept");
    let c3_after = prior_grid(&world, "Contour3", tool_r);
    assert_ne!(c3_after, c3_before, "editing Contour2 served Contour3 the pre-edit prior grid");

    let (fresh_w, mut fresh_h, _, fresh_top) = document_with(66.0, 12.0, [-90.0, 0.0, 0.0]);
    fresh_h.execute(&fresh_w, EditOperationParams::new(&fresh_w, "Contour2", contour(fresh_top, fresh_top - 10.0)).expect("edit fresh Contour2"));
    generate(&fresh_w, &mut fresh_h, "Contour2");
    let fresh_c3 = CreateOperation::new(&fresh_w, "Contour3", TOOL, SrcRef::Entity("part".into()), contour(fresh_top, fresh_top - 4.0)).expect("create fresh Contour3");
    fresh_h.execute(&fresh_w, fresh_c3);
    assert_eq!(c3_after, prior_grid(&fresh_w, "Contour3", tool_r), "Contour3's prior differs from a fresh world");
}

/// Editing the origin setup's raw stock or the carried setup's turn also
/// moves the key, sweeps once, differs from before, and matches a fresh
/// world.
#[test]
fn origin_stock_and_turn_edits_sweep_the_prior_again_once() {
    let (world, mut h, tool_r, _) = document_with(66.0, 4.0, [-90.0, 0.0, 0.0]);
    let s0 = carried_prior_sweeps();
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s0, "initial regenerate did not read the cache");
    let before = prior_grid(&world, "Contour2", tool_r);

    // 1. Origin stock edit (66x66x20 -> 74x74x20 on Setup1).
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 74.0, dy: 74.0, dz: 20.0 }, at).expect("wider stock"));
    generate(&world, &mut h, "Face1");
    generate(&world, &mut h, "Contour1");
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let s1 = carried_prior_sweeps();
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s1 + 1, "editing origin stock served the cached prior");
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s1 + 1, "the prior swept after origin stock edit was not kept");
    let after_stock = prior_grid(&world, "Contour2", tool_r);
    assert_ne!(after_stock, before, "editing origin stock served the pre-edit prior grid");
    let (fresh_stock, _, _, _) = document_with(74.0, 4.0, [-90.0, 0.0, 0.0]);
    assert_eq!(after_stock, prior_grid(&fresh_stock, "Contour2", tool_r), "stock-edited prior differs from a fresh world");

    // 2. Setup turn edit ([-90, 0, 0] -> [180, 0, 0] on Setup2).
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [180.0, 0.0, 0.0]).expect("flip Setup2"));
    let top_flip = parts_facets_in(&world, Some("Setup2")).iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    h.execute(&world, EditOperationParams::new(&world, "Contour2", contour(top_flip, top_flip - 6.0)).expect("edit Contour2 heights"));
    let s2 = carried_prior_sweeps();
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s2 + 1, "editing Setup2's turn served the cached prior");
    generate(&world, &mut h, "Contour2");
    assert_eq!(carried_prior_sweeps(), s2 + 1, "the prior swept after turn edit was not kept");
    let after_turn = prior_grid(&world, "Contour2", tool_r);
    assert_ne!(after_turn, after_stock, "editing Setup2's turn served the pre-turn prior grid");
    let (fresh_turn, _, _, _) = document_with(74.0, 4.0, [180.0, 0.0, 0.0]);
    assert_eq!(after_turn, prior_grid(&fresh_turn, "Contour2", tool_r), "turn-edited prior differs from a fresh world");
}
