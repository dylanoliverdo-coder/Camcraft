//! #10184: the report's own job, end to end. A 3D Pocket with entry Ramp
//! and no ramp angle posts a program whose feed moves go down into the
//! block at the default ramp angle (3 deg) or less, on each strategy, on
//! one level and on two, in a millimetre and in an inch document. A tool
//! that states a maximum ramp angle of 3 deg has nothing to name on it.
//!
//! The judge reads the posted words alone.
//!
//! Gate map (#10184): covers app::operation (generate, Pocket3D),
//! app::posting, motion::machining3d (descent, descent_ramp), sim::verify
//! (ramp_limit).
//! Provenance: our own regression from the #10184 report (a 40 x 36 x 9
//! block with a closed 20 x 16 x 5 pocket, D6); no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetUnits};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::links::DEFAULT_RAMP_ANGLE;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, OpStatus, OpType, SrcRef, seed_params, status_of};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::units::Unit;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const TOP: f64 = 9.0;
const TOOL: &str = "EM-0600-4FL";
const STRATEGIES: [PocketStrategy; 4] =
    [PocketStrategy::Adaptive, PocketStrategy::OffsetRings, PocketStrategy::Waterline, PocketStrategy::Zigzag];

fn block_with_pocket() -> Mesh {
    let ring = |x: f64, y: f64, z: f64| [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(x, y)| Point3::new(x, y, z));
    let v = [ring(20.0, 18.0, 0.0), ring(20.0, 18.0, TOP), ring(10.0, 8.0, TOP), ring(10.0, 8.0, 4.0)].concat();
    let mut t = vec![
        Triangle::new(v[0], v[2], v[1]),
        Triangle::new(v[0], v[3], v[2]),
        Triangle::new(v[12], v[13], v[14]),
        Triangle::new(v[12], v[14], v[15]),
    ];
    for r in 0..3 {
        for k in 0..4 {
            let (a, b) = (4 * r + k, 4 * r + (k + 1) % 4);
            t.push(Triangle::new(v[a], v[b], v[b + 4]));
            t.push(Triangle::new(v[a], v[b + 4], v[a + 4]));
        }
    }
    Mesh::from_facets(t)
}

/// The report's operation, generated: `limit` is the tool's stated maximum
/// ramp angle.
fn job(unit: Unit, how: PocketStrategy, step: f64, limit: Option<f64>) -> World {
    let w = new_world();
    let mut h = History::default();
    if unit == Unit::Inches {
        h.execute(&w, SetUnits::new(&w, unit).expect("units"));
    }
    h.execute(&w, ImportModel::from_mesh("p", block_with_pocket()));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 40.0, dy: 36.0, dz: TOP }, Location::default()).expect("stock"));
    let mut tool: Tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    tool.catalog.max_ramp_deg = limit;
    h.execute(&w, AddTool::new(&w, TOOL, tool).expect("tool"));
    let mut params = seed_params(OpType::Pocket3D.ordinal());
    let OpParams::Pocket3D { strategy, stepover, stock_to_leave, stepdown, entry, feed, plunge_feed, clearance_z, top_z, bottom_z, .. } = &mut params
    else {
        unreachable!("Pocket3D seed");
    };
    (*strategy, *entry) = (how, Entry3D::Ramp);
    (*stepover, *stock_to_leave, *stepdown) = (2.5, 0.2, step);
    (*feed, *plunge_feed) = (800.0, 200.0);
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(29.0), Height::fixed(TOP), Height::fixed(4.0));
    h.execute(&w, CreateOperation::new(&w, "J", TOOL, SrcRef::Entity("p".into()), params).expect("create"));
    h.execute(&w, GenerateOperation::new(&w, "J").expect("generate"));
    let e = model::find_by_name(&w, "J").expect("op");
    assert_eq!(status_of(&w, &e), OpStatus::Ok, "{how:?}");
    w
}

/// The steepest feed that goes down into the block in the posted `nc`,
/// degrees, and how many go down. A feed straight down counts as 90 deg
/// where it ends under the floor that is cut so far.
fn steepest(nc: &str, scale: f64) -> (f64, usize) {
    let (mut at, mut feeding, mut worst, mut count, mut floor) = ([0.0_f64; 3], false, 0.0_f64, 0, TOP);
    for line in nc.lines().filter(|l| !l.contains("G28") && !l.contains("G53") && !l.starts_with('(')) {
        let mut to = at;
        let mut moves = false;
        for word in line.split_whitespace() {
            match word {
                "G0" | "G00" => feeding = false,
                "G1" | "G01" => feeding = true,
                "G2" | "G02" | "G3" | "G03" => panic!("an arc: {line}"),
                _ => {}
            }
            for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                if let Some(v) = word.strip_prefix(letter).and_then(|v| v.parse::<f64>().ok()) {
                    (to[k], moves) = (v * scale, true);
                }
            }
        }
        if !moves {
            continue;
        }
        let (run, drop) = ((to[0] - at[0]).hypot(to[1] - at[1]), at[2] - to[2]);
        if feeding && drop > 1e-6 && to[2] < floor - 1e-3 {
            count += 1;
            worst = worst.max(drop.atan2(run).to_degrees());
        }
        if feeding && drop.abs() < 1e-6 && run > 1.0 {
            floor = floor.min(to[2]);
        }
        at = to;
    }
    (worst, count)
}

#[test]
fn a_posted_3d_pocket_with_no_ramp_angle_goes_down_at_the_default_angle() {
    for (unit, scale, word) in [(Unit::Millimeters, 1.0, "G21"), (Unit::Inches, 25.4, "G20")] {
        for how in STRATEGIES {
            for step in [5.0, 2.5] {
                let w = job(unit, how, step, None);
                let nc = posting::post_setup_unwritten(&w).expect("the job posts").program;
                assert!(nc.lines().any(|l| l.split_whitespace().any(|t| t == word)), "{word}: {nc}");
                let (deg, count) = steepest(&nc, scale);
                println!("#10184 {word} {how:?} step {step}: {deg:.2} deg over {count} feeds down");
                assert!(count > 0, "{word} {how:?} {step}: no way down is read\n{nc}");
                // The posted decimals round a short leg.
                assert!(deg <= DEFAULT_RAMP_ANGLE + 0.1, "{word} {how:?} {step}: {deg:.1} deg into the block\n{nc}");
            }
        }
    }
}

/// #5447: Verify names an entry that is steeper than the tool permits.
#[test]
fn a_tool_that_permits_the_default_angle_has_no_ramp_to_name() {
    for how in STRATEGIES {
        for (limit, named) in [(3.0, false), (1.0, true)] {
            let w = job(Unit::Millimeters, how, 5.0, Some(limit));
            let tp = model::find_by_name(&w, "J").and_then(|e| model::toolpath_of(&w, &e)).expect("a cached path");
            let steep: Vec<_> = tp.warnings.iter().filter(|w| matches!(w, Warning::RampTooSteep { .. })).collect();
            assert_eq!(!steep.is_empty(), named, "{how:?} limit {limit}: {steep:?}");
        }
    }
}
