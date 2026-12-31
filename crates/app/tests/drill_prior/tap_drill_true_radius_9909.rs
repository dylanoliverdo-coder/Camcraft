//! #9909: the stock simulation sweeps a paired tap drill at its true
//! radius, and the thread's minor band (#6125) is a credit of the verdict,
//! only where the model draws the wall at the thread's D1.
//!
//! Provenance: ISO 724 and ISO 965-1 (M8 x 1.25: D1 6.647, 6H band to
//! 6.912); our own fixtures.

use flecs_ecs::prelude::World;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::verification_gate;
use camcraft_app::setup_align::{AlignPreset, parts_facets_in};
use camcraft_app::stock_sim::{ProgramSim, simulate_document};
use camcraft_app::tools::{Tool, ToolKind};

use crate::thread_support::*;

const MILL: &str = "EM-0600-4FL";

/// How the hole is threaded.
#[derive(Clone, Copy, Debug)]
enum By {
    Tap,
    /// A thread mill on a hole record of this radius.
    Mill(f64),
}

fn add(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) {
    let op = CreateOperation::new(world, name, tool, SrcRef::Entity("disc".into()), params);
    h.execute(world, op.unwrap_or_else(|e| panic!("{name}: {e}")));
}

/// The disc `mesh` in Setup1, with a drill of `diameter` to `DRILL_FLOOR`
/// and the M8 x 1.25 thread on its axis; only the drill is generated, so
/// the tap is taken out of the program by `drill_only`.
fn job_on(mesh: Mesh, diameter: f64, by: By) -> (World, History) {
    job_at(mesh, [0.0, 0.0], DRILL_FLOOR, diameter, by)
}

/// [`job_on`] with the part and its hole moved by `at` in the stock, and
/// the drill down to `floor`.
fn job_at(mesh: Mesh, at: [f64; 2], floor: f64, diameter: f64, by: By) -> (World, History) {
    let moved = |p: Point3| Point3::new(p.x + at[0], p.y + at[1], p.z);
    let mesh = Mesh::from_facets(mesh.facets.iter().map(|t| Triangle::new(moved(t.a), moved(t.b), moved(t.c))).collect());
    let placed = |mut params: OpParams| {
        if let OpParams::Drill { holes, .. } | OpParams::Thread { holes, .. } = &mut params {
            holes.iter_mut().for_each(|h| h.xy = Point2::new(at[0], at[1]));
        }
        params
    };
    let (world, mut h) = bare_world_of(mesh, &[(MULTI, catalog_tool(MULTI)), (MILL, catalog_tool(MILL))]);
    let tap = Tool { kind: ToolKind::Tap, diameter: 8.0, shank_d: 6.0, pitch: 1.25, flute_len: 20.0, ..catalog_tool("DR-0600") };
    h.execute(&world, AddTool::new(&world, "TAP-M8", tap).expect("tap"));
    h.execute(&world, AddTool::new(&world, DRILL, tap_drill(diameter)).expect("drill"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    add(&world, &mut h, "Drill1", DRILL, placed(drill(diameter * 0.5, floor)));
    match by {
        By::Tap => {
            let mut params = drill(R_M8, FLOOR);
            if let OpParams::Drill { cycle, .. } = &mut params {
                *cycle = CycleChoice::Tap;
            }
            add(&world, &mut h, "Thread1", "TAP-M8", placed(params));
        }
        By::Mill(r) => add(&world, &mut h, "Thread1", MULTI, placed(thread(r, None, ThreadHand::Right, true))),
    }
    for op in ["Drill1", "Thread1"] {
        h.execute(&world, GenerateOperation::new(&world, op).unwrap_or_else(|e| panic!("{op}: {e}")));
    }
    (world, h)
}

fn job(wall: f64, diameter: f64, by: By) -> (World, History) {
    job_on(disc_with_hole(wall), diameter, by)
}

/// The disc with a through hole of `radius`, open in both faces.
fn through_disc(radius: f64) -> Mesh {
    let at = |r: f64, k: usize, z: f64| {
        let a = std::f64::consts::TAU * (k % 96) as f64 / 96.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut f = Vec::new();
    // The profile of the ring, turned about the axis: rim, top, hole, bottom.
    let ring = [(18.0, BOTTOM), (18.0, TOP), (radius, TOP), (radius, BOTTOM), (18.0, BOTTOM)];
    for k in 0..96 {
        for w in ring.windows(2) {
            let ((r0, z0), (r1, z1)) = (w[0], w[1]);
            let (a, b, c, d) = (at(r0, k, z0), at(r0, k + 1, z0), at(r1, k + 1, z1), at(r1, k, z1));
            f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        }
    }
    Mesh::from_facets(f)
}

/// Setup2 holds the part turned over and faces it, on the carried stock.
fn turned_over(world: &World, h: &mut History) {
    h.execute(world, CreateSetup::new(world, None, Some("Setup1")).expect("Setup2"));
    h.execute(world, AlignPartToSetup::preset(world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let top = parts_facets_in(world, Some("Setup2")).iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None, stepover: 3.0,
        clearance_z: Height::fixed(top + 30.0), cut_z: Height::fixed(top), top_z: None,
        stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true,
        picks: Default::default(),
    };
    add(world, h, "Face2", MILL, face);
    h.execute(world, GenerateOperation::new(world, "Face2").expect("Face2"));
}

fn sim(world: &World) -> ProgramSim {
    simulate_document(world).expect("the program simulates")
}

/// What refuses the post, without the feed limits of the default machine
/// (the tap's feed is over them; they are not a subject here).
fn refusals(world: &World) -> Vec<String> {
    verification_gate(world).into_iter().filter(|l| !l.starts_with("default machine")).collect()
}

/// The stock columns whose centre stands between `r0` and `r1` of the
/// axis, and how many of them still stand at the top face.
fn ring(sim: &ProgramSim, r0: f64, r1: f64) -> (usize, usize) {
    let v = &sim.surface.verts;
    let (mut all, mut standing) = (0, 0);
    for t in &sim.surface.tris {
        let p = t.map(|i| v[i as usize]);
        if p.iter().any(|q| (q.z - p[0].z).abs() > 1e-9) {
            continue; // a wall of the sheet
        }
        let mid = |f: fn(&Point3) -> f64| {
            0.5 * (p.iter().map(f).fold(f64::INFINITY, f64::min) + p.iter().map(f).fold(f64::NEG_INFINITY, f64::max))
        };
        let d = mid(|q| q.x).hypot(mid(|q| q.y));
        if d > r0 && d < r1 {
            all += 1;
            standing += usize::from(p[0].z > TOP - 0.01);
        }
    }
    (all, standing)
}

#[test]
fn a_tap_drill_clears_its_true_radius_and_is_no_gouge_at_a_wall_drawn_at_d1() {
    for by in [By::Tap, By::Mill(R_M8)] {
        let (world, _) = job(R_M8, 6.8, by);
        let s = sim(&world);
        assert_eq!(s.dev.gouge_cells, 0, "{by:?}: worst {} at {:?}", s.dev.max_gouge, s.dev.max_gouge_at);
        let (all, standing) = ring(&s, 3.33, 3.399);
        assert!(all > 0, "{by:?}: the lattice has columns in the drill's ring");
        assert_eq!(standing, 0, "{by:?}: stock stands inside the drill's radius");
        assert_eq!(refusals(&world), Vec::<String>::new(), "{by:?}");
    }
}

#[test]
fn a_drill_wider_than_a_drawn_pilot_hole_is_a_gouge() {
    // Ø6.9 is in the 6H band, but the part has a Ø6.8 hole.
    for by in [By::Tap, By::Mill(3.4), By::Mill(R_M8)] {
        let (world, _) = job(3.4, 6.9, by);
        assert!(sim(&world).dev.gouge_cells > 0, "{by:?}: 0.05 mm past the drawn wall");
        assert!(!refusals(&world).is_empty(), "{by:?}: the post is refused");
        // The drill's own verdict too, not only the simulation.
        let e = model::find_by_name(&world, "Drill1").expect("Drill1");
        let own = model::toolpath_of(&world, &e).expect("path").warnings;
        assert!(own.iter().any(|w| w.blocks_post()), "{by:?}: {own:?}");
        // The drill that the hole is drawn for stays clean.
        let (world, _) = job(3.4, 6.8, by);
        assert_eq!(sim(&world).dev.gouge_cells, 0, "{by:?}: the drawn size");
    }
}

#[test]
fn a_drill_over_the_band_stays_a_gouge() {
    for by in [By::Tap, By::Mill(R_M8)] {
        let (world, _) = job(R_M8, 7.012, by);
        assert!(sim(&world).dev.gouge_cells > 0, "{by:?}: 0.1 mm over the 6H band");
    }
}

#[test]
fn the_credit_follows_the_hole_through_a_turned_setup() {
    // Off the centre, so the turn moves the axis; the drill goes through
    // the part, so the face that the turn brings up has the hole too.
    let (at, floor) = ([1.0, 1.5], BOTTOM - 3.0);
    let (world, mut h) = job_at(through_disc(R_M8), at, floor, 6.8, By::Tap);
    turned_over(&world, &mut h);
    let dev = sim(&world).dev;
    assert_eq!(dev.gouge_cells, 0, "worst {} at {:?}", dev.max_gouge, dev.max_gouge_at);
    // The gouge of a drawn pilot hole follows it too.
    let (world, mut h) = job_at(through_disc(3.4), at, floor, 6.9, By::Tap);
    turned_over(&world, &mut h);
    assert!(sim(&world).dev.gouge_cells > 0, "the turn hides no gouge");
}

#[test]
fn a_countersunk_tapped_hole_drawn_at_d1_is_no_gouge() {
    // The countersink is not cut here: only the drill's own ring counts.
    let mesh = disc_with_profile(&[(R_M8 + 0.7, TOP), (R_M8, TOP - 0.7), (R_M8, DRILL_FLOOR)]);
    let (world, _) = job_on(mesh, 6.8, By::Tap);
    let dev = sim(&world).dev;
    assert_eq!(dev.gouge_cells, 0, "worst {} at {:?}", dev.max_gouge, dev.max_gouge_at);
}
