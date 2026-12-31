//! #7800: a 2D Adaptive (Spiral) of a stadium pocket, straight walls joined
//! by half circles, on the V2 path planner: read against its wall (no
//! gouge), its floor (no uncut stock), its load on a stock and the old
//! planner's path of the same job; the straight walls are finished by line
//! moves.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7800): covers app::operation (generate/v2, generate/v2/pocket).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::quality::{QualitySpec, measure, stock_for};
use flecs_ecs::prelude::World;

use super::super::pocket::{R, TOP, sampled};
use super::super::{FLOOR, OP, TOOL, cached, floor_pick};
use super::LOAD;

/// The half length of the straight walls and the radius of the ends.
const HALF: f64 = 6.0;
const END_R: f64 = 9.0;

/// The distance in XY from `(x, y)` to the spine of the stadium.
fn off_spine(x: f64, y: f64) -> f64 {
    (x.clamp(-HALF, HALF) - x).hypot(y)
}

/// The wall of the stadium, counter-clockwise from (HALF + END_R, 0), with
/// a point on each diagonal through the origin (so that the block's top
/// fan meets the corners of its square).
fn wall() -> Vec<(f64, f64)> {
    let n = 96;
    let mut pts = Vec::new();
    for (cx, a0) in [(HALF, -std::f64::consts::FRAC_PI_2), (-HALF, std::f64::consts::FRAC_PI_2)] {
        for k in 0..=n {
            let a = a0 + std::f64::consts::PI * f64::from(k) / f64::from(n);
            pts.push((cx + END_R * a.cos(), END_R * a.sin()));
        }
    }
    // The diagonals hit the round ends: (x - HALF)^2 + x^2 = END_R^2.
    let d = (HALF + (2.0 * END_R * END_R - HALF * HALF).sqrt()) / 2.0;
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        pts.push((sx * d, sy * d));
    }
    let ang = |p: &(f64, f64)| p.1.atan2(p.0).rem_euclid(std::f64::consts::TAU);
    pts.sort_by(|a, b| ang(a).total_cmp(&ang(b)));
    pts.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9);
    pts
}

/// A 40x40x8 block with one blind stadium pocket down to [`FLOOR`].
fn stadium_block() -> Mesh {
    let w = wall();
    let n = w.len();
    let inner = |i: usize, z: f64| Point3::new(w[i % n].0, w[i % n].1, z);
    let outer = |i: usize, z: f64| {
        let (x, y) = w[i % n];
        let s = x.abs().max(y.abs());
        Point3::new(x * 20.0 / s, y * 20.0 / s, z)
    };
    let mut f = Vec::new();
    for i in 0..n {
        let j = i + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(inner(j, TOP), inner(i, TOP), outer(i, TOP), outer(j, TOP));
        quad(inner(i, TOP), inner(j, TOP), inner(j, FLOOR), inner(i, FLOOR));
        quad(outer(j, TOP), outer(i, TOP), outer(i, 0.0), outer(j, 0.0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, FLOOR), inner(i, FLOOR), inner(j, FLOOR)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(i, 0.0)));
    }
    Mesh::from_facets(f)
}

fn job() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", stadium_block()));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP }, at).expect("stock"));
    let mut p = operation::seed_params(OpType::Adaptive2D.ordinal());
    if let OpParams::Adaptive2D { clearance_z, top_z, bottom_z, stepdown, helix_radius, optimal_load, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *helix_radius, *optimal_load) = (2.5, 1.5, LOAD);
    }
    let create = CreateOperation::new(&world, OP, TOOL, floor_pick(&world), p).expect("adaptive");
    h.execute(&world, create);
    (world, h)
}

/// The wall samples that `path` cuts into, and the floor points of each
/// level that no cut reaches, and the rapids that run under the stock top
/// but straight up.
fn misses(path: &Toolpath, levels: &[f64]) -> (usize, usize, usize) {
    // The facets of the round ends: their mid points are nearer the spine
    // than their corners by the chord sag (96 chords on a half turn).
    let sag = END_R * (1.0 - (std::f64::consts::PI / 192.0).cos());
    let reach = END_R - sag - R + 0.005;
    let (mut gouges, mut low) = (0, 0);
    for m in &path.moves {
        if m.kind == MoveKind::Rapid {
            let up = m.to.z >= m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9;
            low += usize::from(!(up || (m.from.z >= TOP && m.to.z >= TOP)));
            continue;
        }
        gouges += sampled(m).into_iter().filter(|p| p.z < TOP - 1e-9 && off_spine(p.x, p.y) > reach).count();
    }
    let mut uncut = 0;
    for &z in levels {
        let cuts: Vec<Point3> =
            path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9).flat_map(sampled).collect();
        for i in -32..=32 {
            for k in -20..=20 {
                let (x, y) = (f64::from(i) * 0.5, f64::from(k) * 0.5);
                if off_spine(x, y) > END_R - sag - 0.02 {
                    continue;
                }
                let near = cuts.iter().map(|p| (p.x - x).hypot(p.y - y)).fold(f64::INFINITY, f64::min);
                uncut += usize::from(near > R + 0.03);
            }
        }
    }
    (gouges, uncut, low)
}

/// The largest load (ae/D) of the feeds of `path` on a solid stock inside
/// the wall.
fn load(path: &Toolpath) -> f64 {
    let pts = wall().into_iter().map(|(x, y)| Point2::new(x, y)).collect();
    let region = Region::new(vec![Loop::new(pts).expect("wall")]).expect("region");
    let spec = QualitySpec::new(2.0 * R);
    let mut stock = stock_for(&region, TOP, FLOOR, 2.0 * R, &spec).expect("stock");
    measure(path, &mut stock, &spec).expect("measure").max_load()
}

#[test]
fn v2_adaptive_of_a_pocket_with_straight_walls_finishes_them_with_lines_and_is_no_worse_than_the_old_planner() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job();
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 plans the straight walls"));
    let path = cached(&world).expect("path");
    let levels = [5.5, FLOOR];
    assert_eq!(misses(&path, &levels), (0, 0, 0), "V2: no gouge, no uncut floor and no rapid under the stock top");
    let most = load(&path);
    assert!(most > 0.0 && most <= LOAD * 1.1, "load {most} above the optimal load {LOAD}");
    // Each straight wall is finished by one G1 move along it on each level.
    let wall_y = END_R - R;
    let along = |m: &&camcraft_app::cl::Move| {
        m.kind == MoveKind::Feed && m.arc.is_none() && (m.from.y.abs() - wall_y).abs() <= 0.005 && (m.to.y.abs() - wall_y).abs() <= 0.005 && (m.to.x - m.from.x).abs() > HALF
    };
    assert!(path.moves.iter().filter(along).count() >= 2 * levels.len(), "a line move on each straight wall of each level");
    let held = verification_gate(&world);
    assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");

    // The old planner's path of the same job does not change; it reads no
    // gouge with the same law, and V2 leaves no more floor than it.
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
