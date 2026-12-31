//! #9237: a Circular vault with Pass start Auto, on the reported job, must
//! not feed deeper than one stepdown. Rows 1 and 3 of the first table
//! (helix radius 1 and 4, stepdown 2) post. Plunge and Ramp post the same way.
//! Provenance: the issue's own job (60 x 60 x 20 block, hole R20.2,
//! EM-1000-4FL, R20 vault); no vendor material.
//!
//! Gate map: covers app::operation::generate (Circular vault, Auto).

use camcraft_app::cl::{ArcPlane, Move, MoveKind};
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use serde_json::json;

const TOOL: &str = "EM-1000-4FL";
const TOP: f64 = 20.0;
const STEP: f64 = 2.0;
const EPS: f64 = 1e-4;
const N: usize = 64;
const HOLE: f64 = 20.2;

/// A 60 x 60 x 20 block about the origin with one round through hole of
/// radius 20.2 (the reported part). The stock is the full box, so the
/// hole's core is uncut when the Circular starts.
fn holed_block() -> Mesh {
    let ang = |i: usize| std::f64::consts::TAU * (i % N) as f64 / N as f64;
    let rim = |i: usize, z: f64| Point3::new(HOLE * ang(i).cos(), HOLE * ang(i).sin(), z);
    let outer = |i: usize, z: f64| {
        let (x, y) = (ang(i).cos(), ang(i).sin());
        let s = x.abs().max(y.abs());
        Point3::new(x * 30.0 / s, y * 30.0 / s, z)
    };
    let mut f = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for i in 0..N {
        let j = i + 1;
        quad(rim(j, TOP), rim(i, TOP), outer(i, TOP), outer(j, TOP));
        quad(rim(i, TOP), rim(j, TOP), rim(j, 0.0), rim(i, 0.0));
        quad(outer(j, TOP), outer(i, TOP), outer(i, 0.0), outer(j, 0.0));
        quad(rim(i, 0.0), rim(j, 0.0), outer(j, 0.0), outer(i, 0.0));
    }
    Mesh::from_facets(f)
}

fn params(entry: &str, helix: f64) -> OpParams {
    let wire = json!({ "circular": {
        "center": [0.0, 0.0],
        "radius": 20.0,
        "vault": true,
        "stepover": 4.0,
        "stock_to_leave": 0.0,
        "clearance_z": 30.0,
        "top_z": TOP,
        "bottom_z": 8.0,
        "stepdown": STEP,
        "feed": 800.0,
        "plunge_feed": 200.0,
        "climb": true,
        "entry": entry,
        "helix_radius": helix,
    } });
    let mut p = project::params_from_json(&wire).expect("Circular parameters");
    if let OpParams::Circular { links, .. } = &mut p {
        links.approach.plunge_height = 5.0;
    }
    p
}

fn job() -> (flecs_ecs::prelude::World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", holed_block()));
    let stock = StockShape::Box {
        dx: 60.0,
        dy: 60.0,
        dz: TOP,
    };
    h.execute(
        &world,
        SetStock::new(&world, stock, Location::default()).expect("stock"),
    );
    (world, h)
}

/// Engagement on the issue's height grid: 0.25 mm, read 0.05 mm inside
/// the tool radius. A plunge through air a ring already cleared adds
/// nothing. Only stock that still stands counts.
fn opening_bite(moves: &[Move]) -> (f64, String) {
    const R: f64 = 5.0;
    const RADIUS: f64 = 20.0;
    const N: usize = 81;
    let mut height = vec![TOP; N];
    let mut deepest = 0.0_f64;
    let mut where_ = String::new();
    let at = |i: usize| RADIUS * i as f64 / (N - 1) as f64;
    for m in moves {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for (x, y, z) in samples(m) {
            let rad = x.hypot(y);
            let cut = z.min(TOP);
            let inner = (rad - R + 0.05).max(0.0);
            let outer = (rad + R - 0.05).min(RADIUS);
            for (i, h) in height.iter_mut().enumerate() {
                let s = at(i);
                if s + 1e-9 < inner || s > outer + 1e-9 {
                    continue;
                }
                let prior = *h;
                let bite = prior - cut;
                if bite > deepest {
                    deepest = bite;
                    where_ = format!("r {s:.3} tool {rad:.3} z {z:.3} prior {prior:.3}");
                }
                if prior > z {
                    *h = z;
                }
            }
        }
    }
    (deepest, where_)
}

/// Straight moves at their ends. An XY helix at sixteen stations, Z
/// riding with the sweep, so one turn is not one sample.
fn samples(m: &Move) -> Vec<(f64, f64, f64)> {
    let Some(arc) = m.arc.filter(|a| a.plane == ArcPlane::Xy) else {
        return vec![(m.from.x, m.from.y, m.from.z), (m.to.x, m.to.y, m.to.z)];
    };
    let (cx, cy) = (arc.center.x, arc.center.y);
    let radius = (m.from.x - cx).hypot(m.from.y - cy);
    let a0 = (m.from.y - cy).atan2(m.from.x - cx);
    let a1 = (m.to.y - cy).atan2(m.to.x - cx);
    let mut sweep = a1 - a0;
    if arc.ccw {
        if sweep <= 1e-12 {
            sweep += std::f64::consts::TAU;
        }
    } else if sweep >= -1e-12 {
        sweep -= std::f64::consts::TAU;
    }
    (0..=16)
        .map(|i| {
            let t = i as f64 / 16.0;
            let a = a0 + sweep * t;
            (cx + radius * a.cos(), cy + radius * a.sin(), m.from.z + (m.to.z - m.from.z) * t)
        })
        .collect()
}

fn assert_within(label: &str, moves: &[Move]) {
    assert!(!moves.is_empty(), "{label}: a posted path has moves");
    let (bite, where_) = opening_bite(moves);
    assert!(
        bite <= STEP + EPS,
        "{label}: posted bite {bite:.3} mm at {where_}, stepdown {STEP}"
    );
}

/// Rows 1 and 3 of the issue's first table posted with no warning.
#[test]
fn vault_auto_rows_of_the_first_table_stay_within_one_stepdown() {
    for helix in [1.0_f64, 4.0] {
        let (world, mut h) = job();
        let params = params("helix", helix);
        h.execute(
            &world,
            CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params)
                .expect("create"),
        );
        let command = GenerateOperation::new(&world, "C1")
            .unwrap_or_else(|e| panic!("helix {helix} must post, refused: {e}"));
        h.execute(&world, command);
        let entity = model::find_by_name(&world, "C1").expect("op");
        let tp = model::toolpath_of(&world, &entity).expect("path");
        assert!(
            !tp.warnings.iter().any(|w| w.blocks_post()),
            "helix {helix} must post: {:?}",
            tp.warnings
        );
        assert_within(&format!("helix {helix}"), &tp.path.moves);
    }
}

/// Plunge and Ramp read the same ladder, and both post.
#[test]
fn vault_auto_plunge_and_ramp_post_within_one_stepdown() {
    for entry in ["plunge", "ramp"] {
        let (world, mut h) = job();
        let params = params(entry, 1.0);
        h.execute(
            &world,
            CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params)
                .expect("create"),
        );
        let command = GenerateOperation::new(&world, "C1")
            .unwrap_or_else(|e| panic!("{entry} must post, refused: {e}"));
        h.execute(&world, command);
        let entity = model::find_by_name(&world, "C1").expect("op");
        let tp = model::toolpath_of(&world, &entity).expect("path");
        assert!(
            !tp.warnings.iter().any(|w| w.blocks_post()),
            "{entry} must post: {:?}",
            tp.warnings
        );
        assert_within(entry, &tp.path.moves);
    }
}
