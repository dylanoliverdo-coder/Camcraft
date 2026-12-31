//! #9137: a shim exactly the contact allowance thick (0.05 mm) that only
//! touches the stock is quiet, on the stock, under it and at its side, in
//! each winding. A body that goes into the stock is still refused: a strap
//! 0.06 mm in, a shim wholly in the block, and the 0.05 mm shim itself when
//! it goes 0.001 mm or 2e-4 mm in. The same holds 3 m from the origin,
//! where the float pad of the meshes is about 3e-6 mm, and for a shim with
//! the f32 corners of an STL file (#9324). Only a body of exactly the
//! allowance thickness sunk by less than the tie `TIE_MM` (1e-4 mm) reads
//! as touching. A 1 mm plate counts from an overlap of 0.05 - 1e-4 mm on:
//! the pin of that is written in literals, so that a changed allowance
//! shows.
//! Provenance: our own shims and straps over plain clamping practice
//! (machine-tool handbooks); no vendor material consulted.
//!
//! Gate map (#9137): covers app::fixture_clash, app::fixture_in_work.
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock, TagFixture};
use camcraft_app::fixture_clash::PENETRATION_MM;
use camcraft_app::fixture_in_work::{FIXTURE_IN_WORK, judge};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0600-4FL";
/// The block's top (mm): the stock is 104 x 24, Z 0..12, X -52..52.
const TOP: f64 = 12.0;
/// How far the far job stands from the origin in X (mm): its meshes have a
/// pad of about 3e-6 mm, three times `TIE_MM`.
const FAR: f64 = 3000.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The box `lo` to `hi`, its facets outward or inward.
fn body(lo: Point3, hi: Point3, outward: bool) -> Vec<Triangle> {
    let all = cube(lo, hi).facets;
    all.iter().map(|t| if outward { *t } else { Triangle::new(t.a, t.c, t.b) }).collect()
}

/// The part 100 x 20, Z 0..10, in its block 104 x 24, Z 0..`top`, both
/// `ox` along X, one face pass over the stock in Setup1, and `steel` as its
/// one fixture.
fn job(steel: Vec<Triangle>, ox: f64, top: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(p(ox - 50.0, -10.0, 0.0), p(ox + 50.0, 10.0, 10.0))));
    let block = StockShape::Box { dx: 104.0, dy: 24.0, dz: top };
    let at = Location { pos: p(ox, 0.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, block, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(23.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(steel)));
    h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
    world
}

/// The refusal of this clause in the post gate's report.
fn held(world: &World) -> Vec<String> {
    let report = posting::verification_report(world);
    report.problems.into_iter().filter(|p| p.contains(FIXTURE_IN_WORK)).collect()
}

/// Each row of `rows` in each winding, in the job at the origin and in the
/// job `FAR` from it (the row moved with it), with what the gate says.
fn read(rows: &[(&str, Point3, Point3)]) -> Vec<(String, Vec<String>, Vec<String>)> {
    let mut out = Vec::new();
    for &(name, lo, hi) in rows {
        for (ox, outward) in [(0.0, true), (0.0, false), (FAR, true), (FAR, false)] {
            let world = job(body(p(lo.x + ox, lo.y, lo.z), p(hi.x + ox, hi.y, hi.z), outward), ox, TOP);
            out.push((format!("{name}, at x {ox}, outward {outward}"), judge(&world).problems, held(&world)));
        }
    }
    out
}

#[test]
fn a_shim_of_the_allowance_that_touches_the_stock_is_quiet() {
    let t = PENETRATION_MM;
    let rows = [
        ("16 x 16 on the top", p(-7.0, -8.0, TOP), p(9.0, 8.0, TOP + t)),
        ("10 x 10 on the top", p(-5.0, -5.0, TOP), p(5.0, 5.0, TOP + t)),
        ("16 x 16 under the block", p(-7.0, -8.0, -t), p(9.0, 8.0, 0.0)),
        ("8 x 16 at the side", p(52.0, -8.0, 2.0), p(52.0 + t, 8.0, 10.0)),
    ];
    let loud: Vec<_> = read(&rows).into_iter().filter(|(_, said, held)| !said.is_empty() || !held.is_empty()).collect();
    assert!(loud.is_empty(), "a shim of {t} mm that only touches is refused: {loud:?}");
}

#[test]
fn a_body_sunk_just_over_the_allowance_is_refused() {
    let rows = [
        // 0.06 mm into the block's top, 10 mm high.
        ("strap 0.06 in", p(-7.0, -8.0, TOP - 0.06), p(9.0, 8.0, TOP + 9.94)),
        // A shim of the allowance wholly in the block: it has no crossing.
        ("shim wholly in", p(-7.0, -8.0, TOP - 0.06), p(9.0, 8.0, TOP - 0.01)),
    ];
    for (name, _, held) in read(&rows) {
        assert_eq!(held.len(), 1, "{name}: {held:?}");
        assert!(held[0].contains("fixture 'bar'") && held[0].contains("the stock '"), "{name}: {held:?}");
    }
}

#[test]
fn the_shim_of_the_allowance_a_micron_in_is_still_refused() {
    // The same 0.05 mm shim, 0.001 mm into the top: only the facet sample
    // sees it (a crossing needs more depth), and it reads as before #9137.
    // And 2e-4 mm in: the tie is 1e-4 mm, so the sample stands 1e-4 mm in
    // the block, 30 stock pads at `FAR` (3.05e-6 mm each); the band that
    // reads as touching ends well before it.
    let t = PENETRATION_MM;
    let s = 2e-4;
    let rows = [
        ("shim 0.001 in", p(-7.0, -8.0, TOP - 0.001), p(9.0, 8.0, TOP - 0.001 + t)),
        ("shim 2e-4 in", p(-7.0, -8.0, TOP - s), p(9.0, 8.0, TOP - s + t)),
    ];
    for (name, _, held) in read(&rows) {
        // A tie that is not far under 0.001 mm (or, for the 2e-4 row, a tie
        // past 2e-4 mm), or a sample deeper than the allowance, makes this
        // shim quiet.
        assert_eq!(held.len(), 1, "{name}: {held:?}");
        assert!(held[0].contains("the stock '"), "{name}: {held:?}");
    }
}

/// `t` with each corner kept as an STL file keeps it: as an `f32`.
fn stl(t: &Triangle) -> Triangle {
    let f = |q: Point3| p(f64::from(q.x as f32), f64::from(q.y as f32), f64::from(q.z as f32));
    Triangle::new(f(t.a), f(t.b), f(t.c))
}

#[test]
fn an_imported_shim_that_touches_the_block_is_quiet() {
    // #9324: an STL keeps f32 corners, so a 0.05 mm shim drawn at Z
    // 32.30..32.35 reads 32.29999924..32.34999847: its lower face is 7.6e-7
    // mm in the block and it is 7.6e-7 mm thin. A sample at the depth less
    // 1e-6 mm stood 5.3e-7 mm in the block; less `TIE_MM` (1e-4 mm) it
    // stands 9.8e-5 mm above it.
    let top = 32.3;
    let mut loud = Vec::new();
    for (ox, outward) in [(0.0, true), (0.0, false), (FAR, true), (FAR, false)] {
        let shim = body(p(ox - 7.0, -8.0, top), p(ox + 9.0, 8.0, top + PENETRATION_MM), outward);
        let world = job(shim.iter().map(stl).collect(), ox, top);
        let (said, held) = (judge(&world).problems, held(&world));
        if !said.is_empty() || !held.is_empty() {
            loud.push((ox, outward, said, held));
        }
    }
    assert!(loud.is_empty(), "an imported shim that only touches is refused: {loud:?}");
}

#[test]
fn a_1_mm_plate_counts_from_0_0499_mm_in() {
    // In literals, not from the constants: the allowance is 0.05 mm and the
    // tie 1e-4 mm, so a plate thicker than the allowance is refused from an
    // overlap of 0.0499 mm on (before #9137: from 0.05). By hand, the plate's
    // lower facet samples 0.0499 mm up: 12.0001 (out of the block) when 0.0498
    // in, 11.99995 (5e-5 in, 16 stock pads at 3 m) when 0.04995 in. The
    // crossings need 0.02 mm clear under 0.03 mm, which neither has. 0.045
    // and 0.055 mm turn red if the allowance is 0.04 or 0.06 mm.
    let plate = |s: f64| (p(-7.0, -8.0, 12.0 - s), p(9.0, 8.0, 13.0 - s));
    let quiet = [("plate 0.045 in", plate(0.045)), ("plate 0.0498 in", plate(0.0498))];
    let loud = [("plate 0.04995 in", plate(0.04995)), ("plate 0.055 in", plate(0.055))];
    let rows = |r: &[(&'static str, (Point3, Point3))]| r.iter().map(|&(n, (lo, hi))| (n, lo, hi)).collect::<Vec<_>>();
    for (name, said, held) in read(&rows(&quiet)) {
        assert!(said.is_empty() && held.is_empty(), "{name}: {said:?} {held:?}");
    }
    for (name, _, held) in read(&rows(&loud)) {
        assert_eq!(held.len(), 1, "{name}: {held:?}");
        assert!(held[0].contains("the stock '"), "{name}: {held:?}");
    }
}
