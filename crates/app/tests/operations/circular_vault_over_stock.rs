//! #9310: a Circular vault with Pass start Outside, a Helix entry and stock over
//! its Top Z. The levels of that stock and of the bowl are not equal steps, so a
//! helix turn could be steeper than the turn above it. The job posted with a
//! 4.79 mm cut at a 3 mm stepdown and no warning. With the rule of #9269 it cuts
//! one stepdown.
//!
//! Gate map (#9310): covers app::operation (generate), app::posting,
//! motion::machining2d (circular, circular_levels, ladder_lift, vault_helix).
//!
//! Provenance: our own plate (`common::solid_part`), our own jobs and our own
//! height map; no vendor material.

use super::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::links::Link;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};

const TOP: f64 = 20.0;
/// Half the side of the plate and its stock.
const HALF: f64 = 30.0;

/// A vault from the top of the plate, with `over` of stock over it.
#[derive(Clone, Copy)]
struct Job {
    tool: &'static str,
    /// The tool radius.
    r: f64,
    center: (f64, f64),
    radius: f64,
    leave: f64,
    stepover: f64,
    stepdown: f64,
    depth: f64,
    helix: f64,
    plunge: f64,
    over: f64,
    level: Link,
}

const ROUND: Job = Job {
    tool: "EM-1000-4FL",
    r: 5.0,
    center: (0.0, 0.0),
    radius: 20.0,
    leave: 0.0,
    stepover: 4.0,
    stepdown: 3.0,
    depth: 12.0,
    helix: 4.0,
    plunge: 5.0,
    over: 3.0,
    level: Link::KeepDown,
};

/// The cached path of the job after it posted, or the refusal of Generate.
fn vault(j: &Job) -> Result<Toolpath, String> {
    let world = new_world();
    let mut h = History::default();
    let (o, i) = (rect(-HALF, -HALF, HALF, HALF), circle(j.center, j.radius + 0.2, 128));
    let mut f = Vec::new();
    walls(&o, 0.0, TOP, true, &mut f);
    walls(&i, 0.0, TOP, false, &mut f);
    cap(&o, Some(&i), 0.0, false, &mut f);
    cap(&o, Some(&i), TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: TOP + j.over };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == j.tool).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, j.tool, tool).expect("tool"));
    let mut op = project::params_from_json(&serde_json::json!({ "circular": {
        "center": [j.center.0, j.center.1], "radius": j.radius, "vault": true, "pass_start": "outside",
        "stepover": j.stepover, "stock_to_leave": j.leave, "clearance_z": 35.0,
        "top_z": TOP, "bottom_z": TOP - j.depth, "stepdown": j.stepdown,
        "feed": 800.0, "plunge_feed": 200.0, "climb": true,
        "entry": "helix", "helix_radius": j.helix,
    } }))
    .expect("Circular parameters");
    if let OpParams::Circular { links, .. } = &mut op {
        links.approach.plunge_height = j.plunge;
        links.level = j.level;
    }
    h.execute(&world, CreateOperation::new(&world, "C1", j.tool, SrcRef::Entity("part".into()), op).expect("create"));
    let generate = GenerateOperation::new(&world, "C1").map_err(|e| e.to_string())?;
    h.execute(&world, generate);
    posting::post_setup_unwritten(&world).expect("the job posts");
    let e = model::find_by_name(&world, "C1").expect("op");
    Ok(model::toolpath_of(&world, &e).expect("cached path"))
}

/// The deepest bite of a feed in the plain box stock with its top at `top0`, on
/// a 0.25 mm grid. The tool removes with its full radius. A bite counts when the
/// cell is 0.07 mm inside it, from the height that the cell had before the rim
/// came: the edge alone is no bite, and the rim hides none.
fn deepest(t: &Toolpath, r: f64, top0: f64) -> f64 {
    let cell = 0.25;
    let n = (2.0 * HALF / cell) as usize;
    // Each cell: its height, the height before the tool came, and the step at
    // which the tool was last over it.
    let mut cells = vec![(top0, top0, 0_usize); n * n];
    let (mut worst, mut now) = (0.0_f64, 1_usize);
    let span = |c: f64| (((c - r + HALF) / cell).floor().max(0.0) as usize)..(((c + r + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in &t.path.moves {
        now += 1;
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for (a, b) in m.segments3(0.002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / 0.1).ceil().max(1.0) as usize;
            for s in 1..=steps {
                now += 1;
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= top0 {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let off = (cx - px).hypot(cy - py);
                        if off > r {
                            continue;
                        }
                        let (h, before, seen) = &mut cells[j * n + i];
                        if *seen + 2 < now {
                            *before = *h;
                        }
                        *seen = now;
                        *h = h.min(pz);
                        if off <= r - 0.07 {
                            worst = worst.max(*before - pz);
                            *before = *h;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The jobs that cut deeper than one stepdown, each with its reading.
fn deep(jobs: &[Job]) -> Vec<String> {
    let mut deep = Vec::new();
    for j in jobs {
        let label = format!("radius {}, stock {} over, stepdown {}, {:?}", j.radius, j.over, j.stepdown, j.level);
        let t = vault(j).unwrap_or_else(|e| panic!("{label}: {e:.300}"));
        let d = deepest(&t, j.r, TOP + j.over);
        assert!(d > 0.9 * j.stepdown, "{label}: the path cuts the stock, {d:.3}");
        if d > j.stepdown + 1e-3 {
            deep.push(format!("{label}: {d:.3} mm deep"));
        }
    }
    deep
}

/// These jobs posted with cuts of 4.792, 3.194 and 2.486 mm before #9269.
#[test]
fn a_posted_vault_under_stock_over_top_z_cuts_one_stepdown() {
    let deep = deep(&[ROUND, Job { over: 2.0, stepdown: 2.0, ..ROUND }, Job { stepdown: 1.5, ..ROUND }]);
    assert!(deep.is_empty(), "{deep:#?}");
}

/// The three jobs of the issue that have all their inputs. Before #9269 the first
/// one posted with a cut of 1.597 mm at a 0.980 mm stepdown and the second one with
/// 1.760 mm at 1.654 mm, and the third one was refused. The first one posts one
/// stepdown now. The two others are refused by name, and a path of one stepdown is
/// right for them too.
#[test]
fn the_jobs_of_the_issue_cut_one_stepdown_or_are_refused_by_name() {
    let small = Job { tool: "EM-0600-4FL", r: 3.0, over: 2.0, ..ROUND };
    let first = Job { radius: 11.061331, stepover: 2.886706, stepdown: 0.979585, depth: 12.650716, helix: 2.696699, ..small };
    let second = Job {
        center: (-6.359471, 8.675372),
        radius: 18.408683,
        leave: 0.3,
        stepover: 2.111491,
        stepdown: 1.654183,
        depth: 10.453245,
        helix: 1.77565,
        plunge: 2.0,
        level: Link::Clearance,
        ..small
    };
    let third = Job { radius: 12.820517, leave: 0.3, stepover: 2.186059, stepdown: 2.244395, depth: 6.510997, helix: 2.363164, ..small };
    let mut posted = vec![first];
    for job in [second, Job { level: Link::Retract, ..second }, third] {
        match vault(&job) {
            Ok(_) => posted.push(job),
            Err(why) => assert!(why.contains("crosses the descent of an earlier ring"), "radius {}: {why:.300}", job.radius),
        }
    }
    let deep = deep(&posted);
    assert!(deep.is_empty(), "{deep:#?}");
}
