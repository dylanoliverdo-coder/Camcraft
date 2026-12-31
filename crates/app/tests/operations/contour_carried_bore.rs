//! #9133: the hole of a plate as an Inside 2D Contour, under a box stock that
//! stands over Top Z by no more than the plunge height. No rapid ends in that
//! stock, so the application gives the entry no `material_top`, and the bore
//! side read the top of the stock as Top Z. The link from the helix cut 7 mm
//! and the Arc transition 4 mm where the stepdown was 4 and 3 mm. Both jobs
//! posted with no warning.
//!
//! Gate map (#9133): covers app::operation (generate, top_stock),
//! motion::machining2d (contour_new_column, contour_bore, contour_entry_arc).
//!
//! Provenance: the inputs of issue #9133, our own plate
//! (`common::solid_part`) and our own height map; no vendor material.

use super::common::solid_part::{cap, rect, walls};

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, feature};
use camcraft_app::links::{Link, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};

const TOOL: &str = "EM-0600-4FL";
const R: f64 = 3.0;
const TOP: f64 = 20.0;
/// Half the side of the plate and its stock, and of the hole.
const HALF: f64 = 35.0;
const HOLE: f64 = 20.0;

struct Job {
    entry: Entry3D,
    transition: Entry3D,
    lead: Lead,
    stepdown: f64,
    plunge_height: f64,
    /// Levels under Top Z.
    levels: f64,
    center_cutting: bool,
    ramp_to_depth: bool,
}

/// The issue's helix: the link from its orbit to the lead-in crosses the core.
const HELIX: Job =
    Job { entry: Entry3D::Arc, transition: Entry3D::Helix, lead: Lead::Perpendicular { length: 3.0 }, stepdown: 4.0, plunge_height: 5.0, levels: 1.0, center_cutting: true, ramp_to_depth: false };

/// The Arc transition in the column that the first entry did not open.
const fn arc(entry: Entry3D) -> Job {
    Job { entry, transition: Entry3D::Arc, lead: Lead::Arc { radius: 1.5 }, stepdown: 3.0, plunge_height: 2.0, levels: 1.0, center_cutting: true, ramp_to_depth: false }
}

/// #9183: the arcs of a tool that does not cut on center.
const NOT_CENTRE: Job = Job { levels: 2.0, center_cutting: false, stepdown: 4.0, plunge_height: 5.0, ..arc(Entry3D::Arc) };

/// The path of `job` with stock `carried` mm over Top Z. The job posts.
fn path(job: &Job, carried: f64) -> Toolpath {
    planned(job, carried).0
}

/// The path, the count of its Verify findings, and the posted program.
fn planned(job: &Job, carried: f64) -> (Toolpath, usize, String) {
    let world = new_world();
    let mut h = History::default();
    let (o, i) = (rect(-HALF, -HALF, HALF, HALF), rect(-HOLE, -HOLE, HOLE, HOLE));
    let mut f = Vec::new();
    walls(&o, 0.0, TOP, true, &mut f);
    walls(&i, 0.0, TOP, false, &mut f);
    cap(&o, Some(&i), 0.0, false, &mut f);
    cap(&o, Some(&i), TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: TOP + carried };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting: job.center_cutting, ..tool }).expect("tool"));
    let part = model::find_by_name(&world, "part").expect("part");
    let features = model::features_of(&world, &part).expect("features");
    let on_rim = |q: &[f64; 3]| (q[2] - TOP).abs() < 1e-6 && q[0].abs().max(q[1].abs()) < HOLE + 1e-6;
    let rim: Vec<GeoSel> = feature::chains(&features)
        .into_iter()
        .filter(|c| {
            let pts = feature::chain_points(&features, c);
            !pts.is_empty() && pts.iter().all(on_rim)
        })
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!rim.is_empty(), "the edges of the hole");
    let src = SrcRef::Selection(rim);
    let mut links = Links { transition: Some(job.transition), level: Link::Clearance, ..Links::PLANAR };
    links.approach.plunge_height = job.plunge_height;
    links.approach.helix_min_radius = 2.0;
    links.approach.ramp_to_depth = job.ramp_to_depth;
    let op = OpParams::Contour {
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(35.0),
        retract_z: Height::fixed(26.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(TOP - job.levels * job.stepdown),
        stepdown: job.stepdown,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: job.lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: job.entry,
        helix_radius: 10.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    };
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, src, op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let program = posting::post_setup_unwritten(&world).expect("the job posts").program;
    let e = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp.path.clone(), tp.warnings.len(), program)
}

/// The deepest bite of a feed and of a rapid in the plain box stock, 0.05 mm
/// inside the tool radius on a 0.25 mm grid.
fn bites(t: &Toolpath, stock: f64) -> [f64; 2] {
    let (cell, r) = (0.25, R - 0.05);
    let n = (2.0 * HALF / cell) as usize;
    let mut top = vec![stock; n * n];
    let mut worst = [0.0_f64; 2];
    let span = |c: f64| (((c - r + HALF) / cell).floor().max(0.0) as usize)..(((c + r + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in &t.moves {
        let slot = usize::from(m.kind == MoveKind::Rapid);
        for (a, b) in m.segments3(0.001) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= stock {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            worst[slot] = worst[slot].max(*h - pz);
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// `slack` over one stepdown is permitted.
fn assert_one_stepdown(job: &Job, carried: f64, slack: f64) {
    let t = path(job, carried);
    let [feed, rapid] = bites(&t, TOP + carried);
    let label = format!("{:?} to {:?}, stock +{carried}", job.entry, job.transition);
    assert!(feed > 1.0, "{label}: the path cuts the stock");
    assert!(feed <= job.stepdown + slack, "{label}: {feed:.3} mm deep, stepdown {}; notes {:?}", job.stepdown, t.notes);
    assert!(rapid <= 1e-3, "{label}: a rapid {rapid:.3} mm in stock; notes {:?}", t.notes);
}

#[test]
fn the_link_from_the_helix_cuts_one_stepdown_under_stock_that_no_entry_dives_into() {
    for carried in [0.0, 1.0, 3.0, 4.0] {
        assert_one_stepdown(&HELIX, carried, 1e-3);
    }
}

#[test]
fn the_arc_transition_in_a_hole_cuts_one_stepdown_under_stock_that_no_entry_dives_into() {
    for entry in [Entry3D::Ramp, Entry3D::Plunge, Entry3D::Helix] {
        for carried in [0.0, 1.0, 2.0] {
            assert_one_stepdown(&arc(entry), carried, 0.05);
        }
    }
}

/// #9183: the lower arc of such a tool has a larger radius than the one above
/// it. Before #9133 it cut 4.671 mm at a stepdown of 4 mm (this measure), and
/// the job posted.
#[test]
fn the_arc_descents_of_a_tool_that_does_not_cut_on_center_cut_one_stepdown() {
    for carried in [0.0, 0.4, 2.0, 4.0] {
        assert_one_stepdown(&NOT_CENTRE, carried, 1e-3);
    }
}

/// #9374: a Ramp transition with ramp to depth after an entry of another
/// kind. The second level went by rapid to the floor of the first one (Z 16),
/// and the program had that rapid. Verify has no finding before or after: the
/// rapid ended on the cut floor.
#[test]
fn a_ramp_to_depth_after_another_entry_posts_no_rapid_to_the_floor_above() {
    for entry in [Entry3D::Helix, Entry3D::Plunge, Entry3D::Arc] {
        let lead = Lead::Perpendicular { length: 3.0 };
        let job = Job { transition: Entry3D::Ramp, lead, stepdown: 4.0, levels: 3.0, ramp_to_depth: true, ..arc(entry) };
        for carried in [0.0, 1.0] {
            let what = format!("{entry:?}, stock +{carried}");
            let (t, findings, program) = planned(&job, carried);
            assert_eq!(findings, 0, "{what}: Verify findings");
            // Each posted rapid with a Z word: over Top Z by the plunge height.
            let z = |l: &str| l.split_whitespace().find_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok());
            let rapids: Vec<f64> = program.lines().filter(|l| l.contains("G00 ") && !l.contains("G53")).filter_map(z).collect();
            assert!(rapids.len() >= 3 && rapids.iter().all(|&z| z >= TOP + 2.0 - 1e-3), "{what}: {rapids:?}; notes {:?}", t.notes);
            assert_one_stepdown(&job, carried, 0.05);
        }
    }
}
