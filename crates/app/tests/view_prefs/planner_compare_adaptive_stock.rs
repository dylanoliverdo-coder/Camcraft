//! #7801: the V2 2D Adaptive leaves the set stock on the walls and plans its
//! levels from the true stock top, read against the wall, the floor, the
//! load on a stock and the old planner on the round pocket.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7801): covers app::operation (generate/v2, generate/v2/pocket).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{GenerateOperation, History, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, HeightReference, OpParams, OpStatus, TOP_STOCK_WARNING};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::quality::{QualitySpec, measure, stock_for};
use flecs_ecs::prelude::World;

use super::super::pocket::stock::leaves;
use super::super::pocket::{R, TOP, planned, sampled};
use super::super::{FACETS, FLOOR, OP, POCKET_R, cached, wall_point};
use super::{LOAD, job, v2};

/// The old planner's path of the same job.
fn v1(world: &World, h: &mut History) -> Toolpath {
    set_planner_choice(world, false);
    h.execute(world, GenerateOperation::new(world, OP).expect("the old planner plans it"));
    cached(world).expect("path")
}

/// The Z of each flat cut of `path`, from the lowest.
fn levels(path: &Toolpath) -> Vec<f64> {
    let mut zs: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z).map(|m| m.to.z).collect();
    zs.sort_by(f64::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    zs
}

/// The farthest tool centre of the feeds of `path` under `top`.
fn reach(path: &Toolpath, top: f64) -> f64 {
    let feeds = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(sampled);
    feeds.filter(|p| p.z < top - 1e-9).map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max)
}

/// The largest load (ae/D) of the feeds of `path` on a solid stock from
/// `top` to the floor that fills the pocket to its wall.
fn load(path: &Toolpath, top: f64) -> f64 {
    let wall = (0..FACETS).map(|i| wall_point(POCKET_R, i, 0.0)).map(|p| Point2::new(p.x, p.y)).collect();
    let region = Region::new(vec![Loop::new(wall).expect("wall")]).expect("region");
    let spec = QualitySpec::new(2.0 * R);
    let mut stock = stock_for(&region, top, FLOOR, 2.0 * R, &spec).expect("stock");
    measure(path, &mut stock, &spec).expect("measure").max_load()
}

/// The path is held at the post as experimental, and by nothing else; the
/// simulation cuts into no wall.
fn held_only_as_experimental(world: &World) {
    let held = verification_gate(world);
    assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");
    assert_eq!(simulate_document(world).expect("the simulation").dev.gouge_cells, 0);
}

fn leave(mm: f64) -> impl Fn(&mut OpParams) {
    move |p| {
        if let OpParams::Adaptive2D { stock_to_leave, .. } = p {
            *stock_to_leave = mm;
        }
    }
}

/// With a stock to leave of 0.5 mm, V2 leaves it on the wall of each level
/// and cuts all the stock inside it, at the optimal load; the old planner
/// comes no nearer to the wall either.
#[test]
fn v2_adaptive_leaves_the_stock_to_leave_on_the_wall() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, leave(0.5));
    let path = v2(&world, &mut h).expect("V2 plans the stock to leave");
    leaves(&path, &[5.5, FLOOR], 0.5, TOP);
    let most = load(&path, TOP);
    assert!(most > 0.0 && most <= LOAD * 1.1, "load {most} above the optimal load {LOAD}");
    held_only_as_experimental(&world);
    let old = v1(&world, &mut h);
    assert!(reach(&old, TOP) <= POCKET_R - R - 0.5 + 0.005, "the old planner leaves it too: {}", reach(&old, TOP));
}

/// With the stock 2 mm over Top of Part, V2 starts its ladder at the stock
/// top: no level is deeper than one stepdown under it, no rapid goes under
/// it, each level comes to the stock to leave of 0.5 mm, and the load holds on
/// the whole stock.
#[test]
fn v2_adaptive_plans_its_levels_from_the_true_stock_top() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let stock_top = TOP + 2.0;
    let left = 0.5;
    let (world, mut h) = job(0.0, stock_top, leave(left));
    let path = v2(&world, &mut h).expect("V2 plans stock over the top");
    let zs = levels(&path);
    let first = zs.last().copied().unwrap_or(f64::NAN);
    assert!(first >= stock_top - 2.5 - 1e-9 && first < stock_top, "the first level under the stock top: {zs:?}");
    assert!(zs.windows(2).all(|w| w[1] - w[0] <= 2.5 + 1e-9), "one stepdown at a time: {zs:?}");
    assert!((zs[0] - FLOOR).abs() < 1e-9, "the last level is the floor: {zs:?}");
    leaves(&path, &zs, left, stock_top);
    let most = load(&path, stock_top);
    assert!(most > 0.0 && most <= LOAD * 1.1, "load {most} above the optimal load {LOAD}");
    held_only_as_experimental(&world);
    // No approach rapid enters the stock, so no note says that one may.
    assert!(path.notes.iter().all(|n| !n.starts_with(TOP_STOCK_WARNING)), "{:?}", path.notes);
    let old = v1(&world, &mut h);
    assert!(levels(&old).last().is_some_and(|z| *z < stock_top), "the old planner plans it: {:?}", levels(&old));
}

/// Stock that stands under Top of Part does not lower the ladder: the levels
/// step from Top of Part, as the operation sets them. The part reaches the
/// stock top here, and Top of Part is 1 mm over both.
#[test]
fn v2_adaptive_keeps_its_levels_from_top_of_part_over_lower_stock() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |p| {
        if let OpParams::Adaptive2D { top_z, .. } = p {
            *top_z = Height::fixed(TOP + 1.0);
        }
    });
    let zs = levels(&v2(&world, &mut h).expect("V2 plans lower stock"));
    let want = [FLOOR, TOP - 4.0, TOP - 1.5];
    assert!(zs.len() == 3 && zs.iter().zip(want).all(|(z, w)| (z - w).abs() < 1e-9), "{zs:?} against {want:?}");
}

/// A cut window that is upside down stays refused under raised stock, and a
/// clearance or retract plane under the stock top is refused by name (as
/// #7957 for 2D Pocket).
#[test]
fn v2_adaptive_refuses_a_window_upside_down_and_a_plane_under_the_stock_top() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |p| {
        if let OpParams::Adaptive2D { bottom_z, .. } = p {
            *bottom_z = Height::of(HeightReference::TopOfStock, -1.0);
        }
    });
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP + 2.0 }, at).expect("stock"));
    let e = v2(&world, &mut h).expect_err("an upside-down window");
    assert!(e.contains("cut top below cut bottom"), "{e}");
    set_planner_choice(&world, false);
    let e = GenerateOperation::new(&world, OP).map(|_| ()).expect_err("the old planner refuses it").to_string();
    assert!(e.contains("cut top below cut bottom"), "{e}");

    let stock_top = TOP + 2.0;
    let (world, mut h) = job(0.0, stock_top, |p| {
        if let OpParams::Adaptive2D { clearance_z, .. } = p {
            *clearance_z = Height::fixed(stock_top - 0.5);
        }
    });
    let e = v2(&world, &mut h).expect_err("clearance in the stock");
    assert!(e.contains("clearance plane below the first cut level"), "{e}");
    let (world, mut h) = job(0.0, stock_top, |p| {
        if let OpParams::Adaptive2D { retract_z, .. } = p {
            *retract_z = Some(Height::fixed(stock_top - 1.0));
        }
    });
    let e = v2(&world, &mut h).expect_err("retract in the stock");
    assert!(e.contains("retract plane sits inside the material"), "{e}");
}

/// A stock to leave that fills the pocket is refused by name and leaves no path.
#[test]
fn v2_adaptive_refuses_a_stock_to_leave_that_fills_the_pocket() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, leave(POCKET_R + 0.5));
    let e = v2(&world, &mut h).expect_err("no room");
    assert!(e.contains("V2 adaptive leaves no room to cut: the stock to leave fills the pocket"), "{e}");
}

/// #8181: V2 plans an Adaptive that leaves stock now, so its path of the old
/// planner reads Stale under V2, where it stayed current before #7801.
#[test]
fn an_adaptive_with_stock_to_leave_reads_stale_under_the_other_planner() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let status = |w: &World| operation::status_of(w, &model::find_by_name(w, OP).expect("op"));
    let (world, mut h) = job(0.0, TOP, leave(0.5));
    assert!(planned(&world), "the stamp counts it as planned by V2");
    v1(&world, &mut h);
    set_planner_choice(&world, true);
    assert_eq!(status(&world), OpStatus::Stale, "a path of the old planner under V2");
    v2(&world, &mut h).expect("the V2 path");
    assert_eq!(status(&world), OpStatus::Ok);
}
