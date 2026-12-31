//! #7800: a 2D Adaptive (Spiral) of two picked pocket outlines on the V2
//! path planner, read against each wall (no gouge), each floor (no uncut
//! stock), its load on a stock and the old planner's path of the same job.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7800): covers app::operation (generate/v2, generate/v2/pocket).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::quality::{QualitySpec, measure, stock_for};
use flecs_ecs::prelude::World;

use super::super::pocket::{R, TOP, sampled};
use super::super::{FACETS, FLOOR, OP, TOOL, cached, wall_point};
use super::LOAD;

/// The radius of each round pocket and the X of its centre.
const HOLE_R: f64 = 7.0;
const CENTRES: [f64; 2] = [-10.0, 10.0];

/// A 40x20x8 block with two blind round pockets down to [`FLOOR`], one in
/// each 20x20 half.
fn two_pockets() -> Mesh {
    let mut f = Vec::new();
    for cx in CENTRES {
        let outer = |i: usize, z: f64| {
            let p = wall_point(1.0, i, z);
            let s = p.x.abs().max(p.y.abs());
            Point3::new(cx + p.x * 10.0 / s, p.y * 10.0 / s, z)
        };
        let inner = |i: usize, z: f64| {
            let p = wall_point(HOLE_R, i, z);
            Point3::new(cx + p.x, p.y, z)
        };
        for i in 0..FACETS {
            let j = i + 1;
            let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
                f.push(Triangle::new(a, b, c));
                f.push(Triangle::new(a, c, d));
            };
            quad(inner(j, TOP), inner(i, TOP), outer(i, TOP), outer(j, TOP));
            quad(inner(i, TOP), inner(j, TOP), inner(j, FLOOR), inner(i, FLOOR));
            // The side of the block, but not the plane where the halves meet.
            if (outer(i, 0.0).x.abs() > 1e-9) || (outer(j, 0.0).x.abs() > 1e-9) {
                quad(outer(j, TOP), outer(i, TOP), outer(i, 0.0), outer(j, 0.0));
            }
            f.push(Triangle::new(Point3::new(cx, 0.0, FLOOR), inner(i, FLOOR), inner(j, FLOOR)));
            f.push(Triangle::new(Point3::new(cx, 0.0, 0.0), outer(j, 0.0), outer(i, 0.0)));
        }
    }
    Mesh::from_facets(f)
}

/// Both floors, picked.
fn floors(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let picks: Vec<GeoSel> = f
        .faces
        .iter()
        .filter(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[2] > 0.5 && (fa.offset - FLOOR).abs() < 1e-6)
        .map(|fa| GeoSel { entity: "part".into(), feature: FeatureSel::Face(fa.id) })
        .collect();
    assert_eq!(picks.len(), 2, "two floor faces");
    SrcRef::Selection(picks)
}

fn job() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", two_pockets()));
    let at = Location { pos: Point3::new(-20.0, -10.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: TOP }, at).expect("stock"));
    let mut p = operation::seed_params(OpType::Adaptive2D.ordinal());
    if let OpParams::Adaptive2D { clearance_z, top_z, bottom_z, stepdown, helix_radius, optimal_load, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *helix_radius, *optimal_load) = (2.5, 1.5, LOAD);
    }
    let create = CreateOperation::new(&world, OP, TOOL, floors(&world), p).expect("adaptive");
    h.execute(&world, create);
    (world, h)
}

/// The distance in XY from `(x, y)` to the nearest pocket centre.
fn off_centre(x: f64, y: f64) -> f64 {
    CENTRES.iter().map(|c| (x - c).hypot(y)).fold(f64::INFINITY, f64::min)
}

/// The points of the wall that `path` cuts into (each sample of a move
/// under the top outside the reach of a tool inside a pocket), and the
/// floor points of each level that no cut reaches, and the rapids that run
/// under the stock top but straight up.
fn misses(path: &Toolpath, levels: &[f64]) -> (usize, usize, usize) {
    let sag = (std::f64::consts::PI / FACETS as f64).cos();
    let reach = HOLE_R * sag - R + 0.005;
    let (mut gouges, mut low) = (0, 0);
    for m in &path.moves {
        if m.kind == MoveKind::Rapid {
            let up = m.to.z >= m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9;
            low += usize::from(!(up || (m.from.z >= TOP && m.to.z >= TOP)));
            continue;
        }
        gouges += sampled(m).into_iter().filter(|p| p.z < TOP - 1e-9 && off_centre(p.x, p.y) > reach).count();
    }
    let mut uncut = 0;
    for &z in levels {
        let cuts: Vec<Point3> =
            path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9).flat_map(sampled).collect();
        for cx in CENTRES {
            for i in 0..=30 {
                let rho = (HOLE_R * sag - 0.02) * f64::from(i) / 30.0;
                for k in 0..120 {
                    let a = std::f64::consts::TAU * f64::from(k) / 120.0;
                    let (x, y) = (cx + rho * a.cos(), rho * a.sin());
                    let near = cuts.iter().map(|p| (p.x - x).hypot(p.y - y)).fold(f64::INFINITY, f64::min);
                    uncut += usize::from(near > R + 0.03);
                }
            }
        }
    }
    (gouges, uncut, low)
}

/// The largest load (ae/D) of the feeds of `path` on a solid stock inside
/// the walls of both pockets.
fn load(path: &Toolpath) -> f64 {
    let wall = |cx: f64| {
        let pts = (0..FACETS).map(|i| wall_point(HOLE_R, i, 0.0)).map(|p| Point2::new(cx + p.x, p.y)).collect();
        Loop::new(pts).expect("wall")
    };
    let region = Region::new(CENTRES.iter().map(|c| wall(*c)).collect()).expect("region");
    let spec = QualitySpec::new(2.0 * R);
    let mut stock = stock_for(&region, TOP, FLOOR, 2.0 * R, &spec).expect("stock");
    measure(path, &mut stock, &spec).expect("measure").max_load()
}

#[test]
fn v2_adaptive_of_two_outlines_cuts_each_whole_without_gouge_and_no_worse_than_the_old_planner() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job();
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 plans both outlines"));
    let path = cached(&world).expect("path");
    let levels = [5.5, FLOOR];
    assert_eq!(misses(&path, &levels), (0, 0, 0), "V2: no gouge, no uncut floor and no rapid under the stock top");
    let most = load(&path);
    assert!(most > 0.0 && most <= LOAD * 1.1, "load {most} above the optimal load {LOAD}");
    // Between the outlines the tool stays at the clearance plane.
    for m in path.moves.iter().filter(|m| (m.from.x < 0.0) != (m.to.x < 0.0)) {
        assert!(m.kind == MoveKind::Rapid && m.from.z >= 20.0 - 1e-9 && m.to.z >= 20.0 - 1e-9, "a crossing under the clearance plane: {m:?}");
    }
    let held = verification_gate(&world);
    assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");

    // The old planner's path of the same job reads no gouge under the same
    // law; its uncut floor points and low rapids are only printed.
    set_planner_choice(&world, false);
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let (old, _) = operation::generate(&world, &op, OP).expect("v1 generates");
    assert!(old.notes.iter().all(|n| !n.contains("experimental")), "{:?}", old.notes);
    // The old planner rapids down into the levels that it cleared, so its
    // rapids under the top are counted, not judged.
    let (old_gouges, old_uncut, old_low) = misses(&old, &levels);
    assert_eq!(old_gouges, 0, "the old planner does not gouge this job");
    eprintln!("the old planner: {old_uncut} floor points of the grid uncut and {old_low} rapids under the top; V2 none");
}
