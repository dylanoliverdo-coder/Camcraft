//! #9441: a 2D Pocket with no declared stock - a tool that is not
//! centre-cutting feeds straight down into part metal above Top of
//! Part, and the job posted with no warning. The thin-stock plunge law
//! (d4) now reads the part's own facets when the setup declares no
//! stock and the model is the source, so a feed plunge that reaches the
//! law over part metal is refused by name and the post is held.
//!
//! What these pins hold on THIS tree: on the solid block the planner
//! substitutes the axial entry descent (with no declared stock the
//! footprint is none, `over_stock` reads true, and plan_core makes a
//! helix or a ramp), so no raw feed reaches the law and the job posts
//! clean. On the issue's own holed block the planner DOES make the
//! straight feed, at the point the issue names (m3-jay, PR #9475), and
//! the (d4) reading refuses it by name - upright and on the B90 plane;
//! the wiring pins below hold that. The sim reach-law pin
//! `a_feed_plunge_over_a_hole_reads_air_and_over_metal_convicts` holds
//! the conviction directly with hand-built moves. A job with a program
//! ahead that cannot be staged is not judged against the uncut mesh:
//! both readings hold back and the path carries the "did not run" note
//! (the class of mkinney: a law that reads the uncut part needs a
//! readable program ahead).
//!
//! The fixture is the issue's job: Offset rings at optimal load 0.3,
//! stepover 1.8, stepdown 3, entry Plunge, Blend off, Top of Part 1 mm
//! under the part top, over EM-0600-4FL marked not centre-cutting (the
//! issue's tool) and the same tool as the catalog ships it. The no-stock
//! pins run the job over a solid block 30 x 22 x 15 (here Z 0..15): a
//! solid block is the simplest world that shows the substitution line,
//! where the feed never reaches the law. The review-fix pins run the
//! issue's own holed block with no stock: there the planner makes the
//! feed and the law refuses it, a program ahead posts with the note,
//! and deleting that program makes the job Stale. The declared-stock
//! twin runs the issue's exact
//! part - a block 30 x 22 x 15 with a 7 x 8 through-hole - under the
//! issue's declared stock, a 30 x 22 x 15 block of the same outline.
//! There the pocket region is the stock minus the part section: the
//! 7 x 8 hole column, which the 6 mm tool fits, and the issue measured
//! that job posts. A solid part cannot carry the issue's same-outline
//! stock (the whole-model validator refuses: the part fills the whole
//! stock outline), and a larger stock leaves a frame whose uncut sliver
//! the thin-stock law convicts - that job must not post.
//!
//! The pins ride in three submodules (the 400-line law): `solid` holds the
//! no-stock pins on the solid block and its declared-stock twin, `holed` the
//! refusal pins on the issue's own holed block, and `ahead` the pins of the
//! program ahead of the issue's job. The fixtures stay here.
//!
//! Provenance: the issue's own fixture (block 30 x 22 with a 7 x 8
//! through-hole, metal above Top of Part, Offset rings, Plunge entry);
//! our own tests.
//!
//! Gate map: covers app::operation (generate's upright and tilted
//! thin-stock wiring, stamp_9441's ahead term), sim::verify
//! (thin_stock law (d4)).

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
use camcraft_app::geometry::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, SrcRef, Tilt};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

#[path = "no_stock_plunge_9441/solid.rs"]
mod solid;
#[path = "no_stock_plunge_9441/holed.rs"]
mod holed;
#[path = "no_stock_plunge_9441/ahead.rs"]
mod ahead;

/// The issue's tool, marked not centre-cutting.
const NC: &str = "P9441-NC";
/// The issue's tool as the catalog ships it: centre-cutting.
const CC: &str = "P9441-CC";

/// The issue's part: a block 30 x 22 x 15 (Z 0..15) with a 7 x 8
/// rectangular through-hole (x in [-3.5, 3.5], y in [-4, 4]). Built as
/// a closed tube: the caps are triangulated from a `Region` (the outer
/// loop and the hole loop; `Region::new` reads the nested loop as a
/// hole and `Region::triangles` keeps it void), and every loop gets its
/// walls. The winding follows the extrude in
/// `crates/app/src/accessory/nest.rs`: a normalized region keeps its
/// material on the left of every loop, so each wall faces away from the
/// material and the solid is closed and outward-facing.
fn holed_block() -> Mesh {
    let outer = Loop::new(vec![
        Point2::new(-15.0, -11.0),
        Point2::new(15.0, -11.0),
        Point2::new(15.0, 11.0),
        Point2::new(-15.0, 11.0),
    ])
    .expect("outer loop");
    let hole = Loop::new(vec![
        Point2::new(-3.5, -4.0),
        Point2::new(3.5, -4.0),
        Point2::new(3.5, 4.0),
        Point2::new(-3.5, 4.0),
    ])
    .expect("hole loop");
    let region = Region::new(vec![outer, hole]).expect("region");
    let caps = region.triangles().expect("cap triangulation");
    let at = |p: Point2, z: f64| Point3::new(p.x, p.y, z);
    let (z0, z1) = (0.0, 15.0);
    let mut tris: Vec<Triangle> = Vec::new();
    for [a, b, c] in caps {
        let ccw = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) >= 0.0;
        let (b, c) = if ccw { (b, c) } else { (c, b) };
        tris.push(Triangle::new(at(a, z1), at(b, z1), at(c, z1)));
        tris.push(Triangle::new(at(a, z0), at(c, z0), at(b, z0)));
    }
    for l in region.loops() {
        let pts = l.points();
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            tris.push(Triangle::new(at(a, z0), at(b, z0), at(b, z1)));
            tris.push(Triangle::new(at(a, z0), at(b, z1), at(a, z1)));
        }
    }
    Mesh::from_facets(tris)
}

/// The issue's tool, marked not centre-cutting, and the tool as the
/// catalog ships it (centre-cutting).
fn add_tools(h: &mut History, world: &World) {
    let em = |centre_cutting: bool| {
        let t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        Tool { center_cutting: centre_cutting, ..t }
    };
    h.execute(world, AddTool::new(world, NC, em(false)).expect("non-CC tool"));
    h.execute(world, AddTool::new(world, CC, em(true)).expect("CC tool"));
}

/// A world: the part, an optional declared stock, both tools.
fn make(part: Mesh, stock: Option<StockShape>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    if let Some(s) = stock {
        h.execute(&world, SetStock::new(&world, s, Location::default()).expect("stock"));
    }
    add_tools(&mut h, &world);
    (world, h)
}

/// The no-stock world: the issue's block, 30 x 22 to Z 15, solid, with
/// no declared stock.
fn world() -> (World, History) {
    make(cube(Point3::new(-15.0, -11.0, 0.0), Point3::new(15.0, 11.0, 15.0)), None)
}

/// The issue's own part, no declared stock: the world where the planner
/// makes the straight feed and the law refuses it.
fn world_holed() -> (World, History) {
    make(holed_block(), None)
}

/// The issue's part turned for the B90 plane, no declared stock.
fn world_holed_tilted() -> (World, History) {
    make(turned(&holed_block()), None)
}

/// (x, y, z) -> (z, x, y): a proper rotation; the part's Z runs along
/// world X, the tool axis of the B90 plane.
fn turned(m: &Mesh) -> Mesh {
    let t = |p: Point3| Point3::new(p.z, p.x, p.y);
    Mesh::from_facets(m.facets.iter().map(|f| Triangle::new(t(f.a), t(f.b), t(f.c))).collect::<Vec<_>>())
}

/// The declared-stock twin's world: the issue's part (block 30 x 22 x 15
/// with a 7 x 8 through-hole) under the issue's declared stock, a
/// 30 x 22 x 15 block of the same outline. The pocket region is the
/// stock minus the part section: the 7 x 8 hole column.
fn world_twin() -> (World, History) {
    make(holed_block(), Some(StockShape::Box { dx: 30.0, dy: 22.0, dz: 15.0 }))
}

/// B90, the issue's tilted plane: local Z is world X, so a fixed height
/// is measured along the tool axis from the plane's origin.
fn tilt90() -> Tilt {
    Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] }
}

/// The issue's job: Offset rings at optimal load 0.3, stepover 1.8,
/// stepdown 3, entry Plunge, Blend off, Top of Part at `top_z` and the
/// clearance 2 mm above it. `tilt` parks the job on the B90 plane for
/// the tilted pin; the heights are then plane-local (along the tool
/// axis).
fn pocket(top_z: f64, clearance: f64, tilt: Option<Tilt>) -> OpParams {
    pocket_with(PocketStrategy::OffsetRings, top_z, clearance, tilt)
}

/// The issue's job with another pocket strategy (the zigzag row of
/// mkinney, PR #9475).
fn pocket_with(strategy: PocketStrategy, top_z: f64, clearance: f64, tilt: Option<Tilt>) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 1.8,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(5.0),
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.3,
        blend_turns: false,
        tilt,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

/// The issue's 2D Offset job: the same numbers as `pocket`, the Offset
/// operation of the issue's screenshot (m3-jay's probe fixture).
fn offset(top_z: f64, tilt: Option<Tilt>) -> OpParams {
    OpParams::Offset2D {
        stepover: 1.8,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(top_z + 2.0),
        retract_z: None,
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(5.0),
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links: camcraft_app::links::Links::PLANAR,
        blend_turns: false,
        blend_radius: None,
        corner_relief: Default::default(),
        tilt,
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

/// The operation ahead of the issue's job: a centre-cutting pocket that
/// cuts from the true top (15) down to `bottom` - it takes the metal
/// above Top of Part away (m3-jay's section 2 fixture).
fn ahead_cc(bottom: f64, tilt: Option<Tilt>) -> OpParams {
    let mut p = pocket(15.0, 17.0, tilt);
    if let OpParams::Pocket { bottom_z, .. } = &mut p {
        *bottom_z = Height::fixed(bottom);
    }
    p
}

fn generate(world: &World, tool: &str, params: OpParams) -> Result<(Toolpath, Vec<Warning>), String> {
    let op = Operation {
        tool: tool.into(),
        src: SrcRef::Entity("part".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    match operation::generate(world, &op, "p9441") {
        Ok((t, w)) => Ok((t, w)),
        Err(e) => Err(e.to_string()),
    }
}

fn centre_cut_plunges(w: &[Warning]) -> Vec<&Warning> {
    w.iter().filter(|w| matches!(w, Warning::CenterCutPlunge { .. })).collect()
}

/// A straight feed of the tool down through the metal band above Top of
/// Part: a Feed or Plunge move, straight (no arc), axial in XY, that
/// starts at or above the part top and ends at or below Top of Part.
/// A substituted helix carries an arc and a ramp travels diagonally, so
/// neither is one of these.
fn straight_feeds_through_band(path: &Toolpath, top_z: f64, part_top: f64) -> Vec<&Move> {
    path.moves.iter().filter(|m| {
        !matches!(m.kind, MoveKind::Rapid)
            && m.arc.is_none()
            && (m.from.x - m.to.x).abs() <= 1e-6
            && (m.from.y - m.to.y).abs() <= 1e-6
            && m.from.z >= part_top
            && m.to.z <= top_z
    }).collect()
}
