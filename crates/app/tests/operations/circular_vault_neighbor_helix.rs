//! #9269: a Circular vault with Pass start Outside whose ring helixes stand
//! beside each other, and one that enters on a ramp and goes down by a helix.
//! The next helix started on the floor above, over stock that stood more than
//! one stepdown over it. The job posted with no warning.
//!
//! Gate map (#9269): covers app::operation (generate), app::posting,
//! motion::machining2d (circular, circular_helix, ladder_links).
//!
//! Provenance: the inputs of issue #9269, our own plate
//! (`common::solid_part`) and our own height map; no vendor material.

use super::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::links::Link;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};

const TOOL: &str = "EM-1000-4FL";
const R: f64 = 5.0;
const TOP: f64 = 20.0;
/// Half the side of the plate and its stock.
const HALF: f64 = 30.0;

/// One vault about (0, `y`), Pass start Outside, Top Z 20, plunge height 5.
#[derive(Clone, Copy, Debug)]
struct Job {
    y: f64,
    radius: f64,
    leave: f64,
    stepover: f64,
    step: f64,
    bottom: f64,
    climb: bool,
    entry: &'static str,
    /// The level transition is Helix, with the automatic pitch.
    then_helix: bool,
    helix: f64,
    /// The pitch of the Helix transition; 0 is the automatic one.
    pitch: f64,
    /// The retract plane over Top Z, with the level link Retract.
    retract: Option<f64>,
}

/// The vault of the report, stock to leave 0.
const REPORT: Job = Job {
    y: 0.0,
    radius: 18.474,
    leave: 0.0,
    stepover: 3.0,
    step: 1.5,
    bottom: 8.0,
    climb: true,
    entry: "helix",
    then_helix: false,
    helix: 5.0,
    pitch: 0.0,
    retract: None,
};

/// The cached path of the vault, after the job posted, or the refusal of its
/// generation.
fn vault(j: Job) -> Result<Toolpath, String> {
    let world = new_world();
    let mut h = History::default();
    let (o, i) = (rect(-HALF, -HALF, HALF, HALF), circle((0.0, j.y), j.radius + 0.2, 128));
    let mut f = Vec::new();
    walls(&o, 0.0, TOP, true, &mut f);
    walls(&i, 0.0, TOP, false, &mut f);
    cap(&o, Some(&i), 0.0, false, &mut f);
    cap(&o, Some(&i), TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: TOP };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut op = project::params_from_json(&serde_json::json!({ "circular": {
        "center": [0.0, j.y], "radius": j.radius, "vault": true, "pass_start": "outside",
        "stepover": j.stepover, "stock_to_leave": j.leave, "clearance_z": 35.0,
        "top_z": TOP, "bottom_z": j.bottom, "stepdown": j.step,
        "feed": 800.0, "plunge_feed": 200.0, "climb": j.climb,
        "entry": j.entry, "helix_radius": j.helix,
    } }))
    .expect("Circular parameters");
    if let OpParams::Circular { links, retract_z, .. } = &mut op {
        links.approach.plunge_height = 5.0;
        links.transition = j.then_helix.then_some(Entry3D::Helix);
        links.helix_pitch = j.pitch;
        if let Some(over) = j.retract {
            *retract_z = Some(Height::fixed(TOP + over));
            links.level = Link::Retract;
        }
    }
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), op).expect("create"));
    let generate = GenerateOperation::new(&world, "C1").map_err(|e| e.to_string())?;
    h.execute(&world, generate);
    posting::post_setup_unwritten(&world).expect("the job posts");
    let e = model::find_by_name(&world, "C1").expect("op");
    Ok(model::toolpath_of(&world, &e).expect("cached path"))
}

/// The deepest bite of a feed in the plain box stock, 0.05 mm inside the tool
/// radius on a 0.25 mm grid.
fn deepest(t: &Toolpath) -> f64 {
    let (cell, r) = (0.25, R - 0.05);
    let n = (2.0 * HALF / cell) as usize;
    let mut top = vec![TOP; n * n];
    let mut worst = 0.0_f64;
    let span = |c: f64| (((c - r + HALF) / cell).floor().max(0.0) as usize)..(((c + r + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in t.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.001) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= TOP {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            worst = worst.max(*h - pz);
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The bite of a job that is planned: at most one stepdown. A refusal names the
/// crossing. `true`: it is planned.
fn safe(j: Job) -> bool {
    match vault(j) {
        Ok(t) => {
            let d = deepest(&t);
            assert!(d > 1.0, "{j:?}: the path cuts the stock");
            assert!(d <= j.step + 1e-3, "{j:?}: {d:.3} mm deep; notes {:?}", t.path.notes);
            true
        }
        Err(why) => {
            assert!(why.contains("crosses the descent of an earlier ring"), "{j:?}: {why}");
            false
        }
    }
}

/// Two rows of the issue: 2.194 mm and 3.279 mm at a 1.5 mm stepdown.
#[test]
fn a_vault_helix_beside_the_helix_of_its_neighbor_cuts_one_stepdown() {
    safe(REPORT);
    safe(Job { y: 10.0 / 3.0, leave: 0.3, ..REPORT });
}

/// The depth of each row, or its refusal: every row is read before one fails.
fn all_safe(jobs: &[Job]) {
    let (mut planned, mut deep) = (0, Vec::new());
    for &j in jobs {
        match vault(j) {
            Ok(t) => {
                let d = deepest(&t);
                println!("{j:?}: {d:.3} mm");
                planned += 1;
                if d <= 1.0 || d > j.step + 1e-3 {
                    deep.push(format!("{j:?}: {d:.3} mm"));
                }
            }
            Err(why) => {
                println!("{j:?}: refused");
                assert!(why.contains("crosses the descent of an earlier ring"), "{j:?}: {why}");
            }
        }
    }
    assert!(deep.is_empty(), "deeper than one stepdown, or no cut: {deep:#?}");
    assert!(planned > 0, "one of the jobs is planned");
}

/// A retract plane under the plunge height makes the helix of one level steeper
/// than that of the next one, which then goes over its high side.
#[test]
fn a_vault_helix_under_a_low_retract_plane_cuts_one_stepdown() {
    let deep = Job { bottom: 2.0, ..REPORT };
    let rows = [(1.5, 2.0), (2.5, 2.0), (2.5, 3.0), (3.0, 1.0), (3.0, 3.0)];
    all_safe(&rows.map(|(helix, over)| Job { helix, retract: Some(over), ..deep }));
}

/// A stated transition pitch over the stepdown, under a steeper Helix entry.
#[test]
fn a_vault_helix_with_a_flatter_pitch_than_the_one_above_cuts_one_stepdown() {
    let rows = [(1.5, 2.0), (2.5, 2.0), (2.5, 3.0), (5.0, 2.0), (5.0, 3.0)];
    all_safe(&rows.map(|(helix, pitch)| Job { helix, pitch, then_helix: true, ..REPORT }));
}

/// The first helix of a ring that entered on a ramp starts over its core.
#[test]
fn a_vault_that_goes_from_a_ramp_to_a_helix_cuts_one_stepdown() {
    let jobs = [1.5, 2.0, 2.5, 3.0].map(|helix| Job { entry: "ramp", then_helix: true, helix, ..REPORT });
    let planned = jobs.into_iter().filter(|&j| safe(j)).count();
    assert!(planned > 0, "one of the jobs is planned");
}

/// The rows of the issue's first comment: a Plunge entry was 2.451 mm deep at a
/// 2 mm stepdown, and an Arc entry was 3.283 mm deep at 3 mm.
#[test]
fn a_vault_that_goes_from_a_plunge_or_an_arc_to_a_helix_cuts_one_stepdown() {
    let base = Job { stepover: 2.5, then_helix: true, ..REPORT };
    for y in [0.0, 10.0 / 3.0] {
        safe(Job { y, radius: 16.5, step: 2.0, bottom: 2.0, helix: 3.0, climb: false, entry: "plunge", ..base });
        safe(Job { y, radius: 18.0, step: 3.0, helix: 2.5, entry: "arc", ..base });
    }
}
