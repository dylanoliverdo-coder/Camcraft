//! #6482: 2D Pocket (`OffsetRings`) and 2D Adaptive (`PassStart::Outside`)
//! with a non-centre-cutting tool whose second dive at the pass start stands
//! completely outside the stock footprint in XY: an axial descent whose full
//! tool disc is clear of known stock falls through air, never into solid.
//!
//! Suite member of `offset_pass_start.rs`.
//!
//! Gate map (#6482): covers app::operation (generate, pass_start_stock),
//! motion::plunge_law, motion::machining2d (levels, descent, descent_dive,
//! ladder_links, entry_warn, pocket_emit, pocket_avoid).
//! Provenance: our own synthetic plate from #6482; no vendor material.

use crate::area_support::*;
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::machining2d::PassStart;
use camcraft_app::operation::HeightReference;
use camcraft_app::tools::Tool;

const EM8_NCC: &str = "EM-0800-NCC";

fn boss_facets(cx: f64, cy: f64, d: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let r = d * 0.5;
    let n = 24;
    let mut tris = Vec::with_capacity(n * 4);
    let mut p0 = Vec::with_capacity(n);
    let mut p1 = Vec::with_capacity(n);
    for i in 0..n {
        let th = std::f64::consts::TAU * i as f64 / n as f64;
        let (sn, cs) = th.sin_cos();
        let (x, y) = (cx + r * cs, cy + r * sn);
        p0.push(Point3::new(x, y, z0));
        p1.push(Point3::new(x, y, z1));
    }
    let bot = Point3::new(cx, cy, z0);
    let top = Point3::new(cx, cy, z1);
    for i in 0..n {
        let j = (i + 1) % n;
        tris.push(Triangle::new(bot, p0[j], p0[i]));
        tris.push(Triangle::new(top, p1[i], p1[j]));
        tris.push(Triangle::new(p0[i], p0[j], p1[j]));
        tris.push(Triangle::new(p0[i], p1[j], p1[i]));
    }
    tris
}

/// Synthetic plate from #6482: 104.5 x 98 x 10 stock (Z 0..10), base Z 0..6.5,
/// eight islands up to Z 10 (5 round bosses, 2 rectangular blocks, 1 windowed rim).
fn plate_world(stock_pad_xy: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let mut facets = cube(Point3::new(-52.25, -49.0, 0.0), Point3::new(52.25, 49.0, 6.5)).facets.to_vec();
    for (cx, cy, d) in [
        (-38.0, 34.0, 10.0),
        (-38.0, -34.0, 7.0),
        (38.0, -36.0, 8.0),
        (30.0, 40.0, 9.0),
        (33.24, -5.0, 8.0),
    ] {
        facets.extend(boss_facets(cx, cy, d, 6.5, 10.0));
    }
    for (x0, y0, x1, y1) in [
        (33.0, 15.0, 47.0, 25.0),
        (-46.0, -9.0, -34.0, 9.0),
        (-17.0, -40.0, 21.0, -36.0),
        (-17.0, 24.0, 21.0, 28.0),
        (-17.0, -36.0, -13.0, 24.0),
        (17.0, -36.0, 21.0, 24.0),
    ] {
        facets.extend(cube(Point3::new(x0, y0, 6.5), Point3::new(x1, y1, 10.0)).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 104.5 + 2.0 * stock_pad_xy, dy: 98.0 + 2.0 * stock_pad_xy, dz: 10.0 },
            Location::default(),
        )
        .expect("stock"),
    );
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, EM8_NCC, Tool { center_cutting: false, ..t }).expect("tool"));
    (world, h)
}

/// Compact synthetic plate for fast `Adaptive2D` runs: 36 x 30 x 10 stock (Z 0..10),
/// base Z 0..6.5, with islands near the +/-X/+/-Y edges and a central bar so
/// `PassStart::Outside` splits outer passes into multiple outside-stock air descents,
/// while larger stock (`stock_pad_xy = 12.0`) covers those descents and refuses.
fn small_plate_world(stock_pad_xy: f64) -> (World, History) {
    let (hx, hy) = (18.0, 15.0);
    let world = new_world();
    let mut h = History::default();
    let mut facets = cube(Point3::new(-hx, -hy, 0.0), Point3::new(hx, hy, 6.5)).facets.to_vec();
    facets.extend(cube(Point3::new(hx - 8.5, -6.0, 6.5), Point3::new(hx - 4.5, 6.0, 10.0)).facets.iter().cloned());
    facets.extend(cube(Point3::new(-hx + 4.5, -6.0, 6.5), Point3::new(-hx + 8.5, 6.0, 10.0)).facets.iter().cloned());
    facets.extend(cube(Point3::new(-9.0, -3.0, 6.5), Point3::new(9.0, 3.0, 10.0)).facets.iter().cloned());
    facets.extend(cube(Point3::new(-4.0, hy - 6.5, 6.5), Point3::new(4.0, hy - 2.5, 10.0)).facets.iter().cloned());
    facets.extend(cube(Point3::new(-4.0, -hy + 2.5, 6.5), Point3::new(4.0, -hy + 6.5, 10.0)).facets.iter().cloned());
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 2.0 * hx + 2.0 * stock_pad_xy, dy: 2.0 * hy + 2.0 * stock_pad_xy, dz: 10.0 },
            Location::default(),
        )
        .expect("stock"),
    );
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, EM8_NCC, Tool { center_cutting: false, ..t }).expect("tool"));
    (world, h)
}

fn run_plate_op(world: &World, h: &mut History, kind: OpType) -> Result<Toolpath, String> {
    run_plate_op_load(world, h, kind, 0.0625)
}

fn run_plate_op_load(world: &World, h: &mut History, kind: OpType, load: f64) -> Result<Toolpath, String> {
    let src = sel("part", top_face(world, "part", 6.5));
    let mut p = pocket(10.0, 6.5);
    if let OpParams::Pocket { strategy, .. } = &mut p {
        *strategy = PocketStrategy::OffsetRings;
    }
    if kind != OpType::Pocket {
        p = operation::retype_params(&p, kind.ordinal());
    }
    match &mut p {
        OpParams::Pocket { pass_start, optimal_load, stepdown, stock_to_leave, top_z, bottom_z, clearance_z, entry, .. }
        | OpParams::Adaptive2D { pass_start, optimal_load, stepdown, stock_to_leave, top_z, bottom_z, clearance_z, entry, .. } => {
            *pass_start = PassStart::Outside;
            *optimal_load = load;
            *stepdown = 10.0;
            *stock_to_leave = 0.12;
            *entry = Entry3D::Helix;
            *top_z = Height { reference: HeightReference::TopOfModel, offset: 0.0 };
            *bottom_z = Height { reference: HeightReference::TopOfModel, offset: -3.5 };
            *clearance_z = Height { reference: HeightReference::TopOfStock, offset: 10.0 };
        }
        _ => {}
    }
    let area = AreaControls { containment: Some(Containment::Outside), extension: 1.0, ..Default::default() };
    h.execute(world, CreateOperation::new(world, "Op", EM8_NCC, src, p.clone()).expect("create"));
    h.execute(world, EditOperationParams::with_area(world, "Op", p, area).expect("area"));
    let g = GenerateOperation::new(world, "Op").map_err(|e| e.to_string())?;
    h.execute(world, g);
    let e = model::find_by_name(world, "Op").expect("op");
    Ok(model::toolpath_of(world, &e).expect("cached path").path.clone())
}

#[test]
fn pocket_outside_second_dive_in_air_past_stock_is_not_refused_as_solid() {
    let (w, mut h) = plate_world(0.0);
    let path = run_plate_op(&w, &mut h, OpType::Pocket)
        .unwrap_or_else(|e| panic!("Pocket with second dive in air outside stock must generate: {e}"));
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 6.5).abs() < 1e-6),
        "Pocket: expected cutting feeds at Z 6.5"
    );
    let air_second_dives = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge && m.from.z > 6.5 + 1e-6 && (m.to.z - 6.5).abs() < 1e-3)
        .filter(|m| (m.to.x.abs() - 52.25).max(0.0).hypot((m.to.y.abs() - 49.0).max(0.0)) >= 4.0 - 1e-3)
        .count();
    assert!(air_second_dives >= 1, "Pocket: expected at least one air plunge past stock edge");
}

#[test]
fn adaptive_outside_second_dive_in_air_past_stock_is_not_refused_as_solid() {
    let (w, mut h) = small_plate_world(0.0);
    let path = run_plate_op_load(&w, &mut h, OpType::Adaptive2D, 0.20)
        .unwrap_or_else(|e| panic!("Adaptive2D with second dive in air outside stock must generate: {e}"));
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 6.5).abs() < 1e-6),
        "Adaptive2D: expected cutting feeds at Z 6.5"
    );
    let air_dives = path
        .moves
        .iter()
        .filter(|m| m.from.z > 6.5 + 1e-6 && (m.to.z - 6.5).abs() < 1e-3)
        .filter(|m| (m.to.x.abs() - 18.0).max(0.0).hypot((m.to.y.abs() - 15.0).max(0.0)) >= 4.0 - 1e-3)
        .count();
    let air_plunges = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge && m.from.z > 6.5 + 1e-6 && (m.to.z - 6.5).abs() < 1e-3)
        .filter(|m| (m.to.x.abs() - 18.0).max(0.0).hypot((m.to.y.abs() - 15.0).max(0.0)) >= 4.0 - 1e-3)
        .count();
    assert!(air_dives >= 2 && air_plunges >= 1, "expected initial + second air descent past stock edge, got dives={air_dives} plunges={air_plunges}");
}

#[test]
fn second_dive_over_larger_stock_still_refuses_non_centre_cutting_tool() {
    let (w, mut h) = plate_world(12.0);
    let err = run_plate_op(&w, &mut h, OpType::Pocket)
        .expect_err("a dive whose disc overlaps larger stock must still refuse");
    assert!(err.contains("not centre-cutting"), "expected centre-cutting refusal, got: {err}");
}

#[test]
fn adaptive_second_dive_over_larger_stock_still_refuses_non_centre_cutting_tool() {
    let (w, mut h) = small_plate_world(12.0);
    let err = run_plate_op_load(&w, &mut h, OpType::Adaptive2D, 0.20)
        .expect_err("Adaptive2D dive whose disc overlaps larger stock must still refuse");
    assert!(err.contains("not centre-cutting"), "expected centre-cutting refusal, got: {err}");
}
