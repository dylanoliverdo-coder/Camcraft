//! #8681 review: the bounds, the footprint and a refused carry follow the
//! block the setup takes over, not the old copy and not the box around it.
//! Provenance: our own fixtures over plain re-clamp practice.

use camcraft_app::commands::{ActivateSetup, AddTool, SetSetupMachine};
use camcraft_app::geometry::{quat_mul, transform_point, Mesh, Point3, Triangle};
use camcraft_app::nc_sim::{simulate_nc_text, NcFindingKind, NcSimError, NcSimOptions, NcSimReport};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_follow::OBLIQUE_STOCK;
use camcraft_app::stock_sim::{stock_bounds, stock_box_xy, stock_grid, CARRY_MACHINE_CHANGE_REFUSAL};
use camcraft_app::tools::catalog;
use camcraft_gcode::ParseOptions;

use super::{
    AlignPartToSetup, CreateSetup, History, ImportModel, SetSetupStockSource, SetStock, World, cube, new_world, TOOL,
};

const PLATE: StockShape = StockShape::Box { dx: 90.0, dy: 70.0, dz: 20.0 };

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

fn same3(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| near(a[k], b[k]))
}

/// Setup1 holds the 90 x 70 x 20 plate. Setup2 is made from it, turned by
/// `deg` (degrees) and takes the stock over.
fn two(deg: [f64; 3]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 16.0))));
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, PLATE, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if deg != [0.0; 3] {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", deg).expect("turn"));
    }
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("source"));
    }
    (world, h)
}

fn replace(world: &World, h: &mut History, shape: StockShape, at: Location) {
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("activate"));
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

/// The box of the mesh `stock_grid` places: the source facets, turned into
/// Setup2. Not the box of that mesh's box.
fn mesh_hull(world: &World) -> (Point3, Point3) {
    let e = camcraft_app::setup::stock_entity(world, Some("Setup1")).expect("source stock");
    let at = camcraft_app::model::transform_of(world, &e).unwrap_or_default();
    let turn = camcraft_app::setup_relative::transform_between(world, "Setup1", "Setup2").expect("turn");
    let placed = Location {
        pos: transform_point(at.pos, turn.pos, turn.rot),
        rot: quat_mul(turn.rot, at.rot),
    };
    let facets = camcraft_app::model::facets_of(world, &e).expect("facets");
    let mut lo = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut hi = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for t in facets.iter() {
        for v in [t.a, t.b, t.c] {
            let w = transform_point(v, placed.pos, placed.rot);
            lo = Point3::new(lo.x.min(w.x), lo.y.min(w.y), lo.z.min(w.z));
            hi = Point3::new(hi.x.max(w.x), hi.y.max(w.y), hi.z.max(w.z));
        }
    }
    (lo, hi)
}

/// A right-triangle prism. Its box has a corner the prism does not.
fn wedge() -> Mesh {
    let p = |x, y, z| Point3::new(x, y, z);
    let (a, b, c) = (p(0.0, 0.0, 0.0), p(40.0, 0.0, 0.0), p(0.0, 20.0, 0.0));
    let (a2, b2, c2) = (p(0.0, 0.0, 16.0), p(40.0, 0.0, 16.0), p(0.0, 20.0, 16.0));
    let t = |u, v, w| Triangle::new(u, v, w);
    Mesh::from_facets(vec![
        t(a, b, c),
        t(a2, c2, b2),
        t(a, b, b2),
        t(a, b2, a2),
        t(b, c, c2),
        t(b, c2, b2),
        t(c, a, a2),
        t(c, a2, c2),
    ])
}

/// Setup1 is turned +30° about Z and Setup2 turns that back. The bound is the
/// 90 x 70 block, not the box of the turned box.
#[test]
fn old_copy_8681_turned_back_bounds_are_the_real_block() {
    let (world, mut h) = two([0.0, 0.0, -30.0]);
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), rot: quat_from_z(30.0) };
    replace(&world, &mut h, PLATE, at);
    let (lo, hi) = stock_bounds(&world, Some("Setup2")).expect("the real block");
    assert!(
        same3([lo.x, lo.y, lo.z], [-45.0, -35.0, -2.0]) && same3([hi.x, hi.y, hi.z], [45.0, 35.0, 18.0]),
        "bound {lo:?}..{hi:?}"
    );
    let solid = stock_grid(&world, Some("Setup2"), 2.0).expect("the grid is the same block");
    assert!(near(solid.stock_z, 18.0), "top {}", solid.stock_z);
}

fn quat_from_z(deg: f64) -> [f64; 4] {
    camcraft_app::geometry::quat_from_euler(0.0, 0.0, deg.to_radians())
}

/// A taken-over box turned 30° about X or Z is the axis-square box that
/// holds it. The NC check reads that box: a rapid in the box is in stock,
/// and a rapid above the box is clear. The program is not refused.
#[test]
fn old_copy_8681_oblique_box_is_the_holding_box() {
    for deg in [[30.0, 0.0, 0.0], [0.0, 0.0, 30.0]] {
        let (world, mut h) = two(deg);
        let aabb = setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("holding box");
        let (lo, hi) = stock_bounds(&world, Some("Setup2")).expect("the bound is the holding box");
        assert!(
            same3([lo.x, lo.y, lo.z], [aabb.min.x, aabb.min.y, aabb.min.z])
                && same3([hi.x, hi.y, hi.z], [aabb.max.x, aabb.max.y, aabb.max.z]),
            "deg {deg:?} bound {lo:?}..{hi:?} box {aabb:?}"
        );
        stock_grid(&world, Some("Setup2"), 2.0).expect("the grid is the holding box");
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let cx = (aabb.min.x + aabb.max.x) * 0.5;
        let cy = (aabb.min.y + aabb.max.y) * 0.5;
        let clear = aabb.max.z + 2.0;
        let above = nc_between(&world, cx, cy, clear, clear + 5.0);
        assert!(
            above.findings.iter().all(|f| f.kind != NcFindingKind::RapidInStock),
            "deg {deg:?} air {:?}",
            above.findings
        );
        let into = nc_between(&world, cx, cy, clear, (aabb.min.z + aabb.max.z) * 0.5);
        assert!(
            into.findings.iter().any(|f| f.kind == NcFindingKind::RapidInStock),
            "deg {deg:?} centre {:?}",
            into.findings
        );
        // A corner of the holding box is outside the turned block. The check
        // still names it, so the box is the stock the reader cut.
        let corner = nc_between(&world, aabb.min.x + 0.5, aabb.min.y + 0.5, clear, (aabb.min.z + aabb.max.z) * 0.5);
        assert!(
            corner.findings.iter().any(|f| f.kind == NcFindingKind::RapidInStock),
            "deg {deg:?} corner {:?}",
            corner.findings
        );
    }
}

fn nc_between(world: &World, x: f64, y: f64, z0: f64, z1: f64) -> NcSimReport {
    let text = format!(
        "%\nO0100 (RAPID)\nG21 G17 G90 G94 G54\nT1 M6\nG0 X{x:.3} Y{y:.3} Z{z0:.3}\nG0 X{x:.3} Y{y:.3} Z{z1:.3}\nM5\nM30\n%"
    );
    let mut parse = ParseOptions::default();
    parse.dialect.initial_position = Point3::new(x, y, z0);
    let opts = NcSimOptions {
        setup: Some("Setup2".into()),
        initial_position_known: true,
        target: Some(Vec::new()),
        fixtures: Some(Vec::new()),
        ..NcSimOptions::default()
    };
    match simulate_nc_text(world, &text, &parse, &opts) {
        Ok(report) => report,
        Err(err) => panic!("an oblique taken-over box is not a refusal: {err}"),
    }
}

/// A bar turned 45° about Z is not square to the axes.
#[test]
fn old_copy_8681_bar_off_axis_has_no_bound() {
    let (world, mut h) = two([0.0, 0.0, 45.0]);
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    replace(&world, &mut h, StockShape::Cylinder { diameter: 90.0, height: 20.0 }, at);
    let err = stock_grid(&world, Some("Setup2"), 2.0).expect_err("oblique");
    assert!(err.contains(OBLIQUE_STOCK), "{err}");
    assert!(stock_bounds(&world, Some("Setup2")).is_none(), "a refused bar has no bound");
}

/// The footprint is the block Setup2 takes over, after Setup1 grows.
#[test]
fn old_copy_8681_grown_source_sets_the_footprint() {
    let (world, mut h) = two([0.0; 3]);
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    replace(&world, &mut h, StockShape::Box { dx: 120.0, dy: 100.0, dz: 20.0 }, at);
    let (x0, x1, y0, y1) = stock_box_xy(&world, Some("Setup2")).expect("the grown box");
    assert!(near(x0, -50.0) && near(x1, 70.0) && near(y0, -50.0) && near(y1, 50.0), "{x0}..{x1}, {y0}..{y1}");
}

/// A bar is not an axis-aligned box, so the footprint is none.
#[test]
fn old_copy_8681_cylinder_source_has_no_footprint() {
    let (world, mut h) = two([0.0; 3]);
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    replace(&world, &mut h, StockShape::Cylinder { diameter: 90.0, height: 25.0 }, at);
    assert!(stock_box_xy(&world, Some("Setup2")).is_none(), "a bar has no box footprint");
}

/// The bound of a wedge is the wedge, turned, not the box it came in.
#[test]
fn old_copy_8681_wedge_bound_is_the_mesh() {
    let (world, mut h) = two([0.0, 0.0, 30.0]);
    h.execute(&world, ImportModel::from_mesh("wedge", wedge()));
    replace(&world, &mut h, StockShape::FromModel { source: "wedge".into() }, Location::default());
    assert!(stock_box_xy(&world, Some("Setup2")).is_none(), "a mesh has no box footprint");
    let (want_lo, want_hi) = mesh_hull(&world);
    let (lo, hi) = stock_bounds(&world, Some("Setup2")).expect("the mesh");
    assert!(
        same3([lo.x, lo.y, lo.z], [want_lo.x, want_lo.y, want_lo.z]) && same3([hi.x, hi.y, hi.z], [want_hi.x, want_hi.y, want_hi.z]),
        "bound {lo:?}..{hi:?}, mesh {want_lo:?}..{want_hi:?}"
    );
}

/// A carry the sim refuses is not the old copy. The grid names the refusal
/// and a rapid under the real top is not judged as clear air.
#[test]
fn old_copy_8681_refused_carry_reads_no_old_copy() {
    let (world, mut h) = two([0.0; 3]);
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    replace(&world, &mut h, StockShape::Box { dx: 90.0, dy: 70.0, dz: 25.0 }, at);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup2")).is_none(), "the carry is refused");
    let err = match stock_grid(&world, Some("Setup2"), 2.0) {
        Err(err) => err,
        Ok(_) => panic!("the old copy was read"),
    };
    assert!(err.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{err}");
    assert!(stock_bounds(&world, Some("Setup2")).is_none());
    assert!(stock_box_xy(&world, Some("Setup2")).is_none());
    let text = "\
%\n\
O0100 (RAPID)\n\
G21 G17 G90 G94 G54\n\
T1 M6\n\
G0 X-80. Y0. Z20.\n\
G0 X80. Y0. Z20.\n\
M5\n\
M30\n\
%";
    let mut parse = ParseOptions::default();
    parse.dialect.initial_position = Point3::new(-80.0, 0.0, 20.0);
    let opts = NcSimOptions {
        setup: Some("Setup2".into()),
        initial_position_known: true,
        target: Some(Vec::new()),
        fixtures: Some(Vec::new()),
        ..NcSimOptions::default()
    };
    match simulate_nc_text(&world, text, &parse, &opts) {
        Err(NcSimError::Refused(why)) => assert!(why.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{why}"),
        other => panic!("the refused carry must not simulate: {other:?}"),
    }
}
