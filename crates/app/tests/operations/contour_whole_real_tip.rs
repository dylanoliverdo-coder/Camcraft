//! The whole-model twin of `real_tip_contour.rs` (#2539, owed after PR
//! #2460): since #2436 a 2D Contour with no faces picked follows the lower,
//! wider sections of the part past the boss foot, so `real_tip_contour.rs`
//! scopes its op to the boss top face. This module drives the same part
//! (a boss with an R3 fillet at its foot, on a plate) through the app's own
//! operation path with the WHOLE part as the source, and pins that the
//! generated path verifies clean under the op's real tip (bull nose) and
//! the flat end mill, with passes at and under the fillet's foot.
//!
//! Gate map: covers app::operation (generate, the verify context's cutter),
//! motion::machining2d (contour_whole, contour_depth), sim::verify.
//!
//! Provenance: our own fixture, the same profile as `real_tip_contour.rs`;
//! no vendor material.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const BULL: &str = "BB-1000-R1";
const FLAT: &str = "EM-1000-4FL";
const FILLET_R: f64 = 3.0;
const FILLET_N: usize = 16;
const WALL: f64 = 10.0;
const TOP: f64 = 10.0;
const FLOOR: f64 = 0.0;

/// The fillet's profile in (x, z), from the floor up to the wall.
fn fillet() -> Vec<(f64, f64)> {
    (0..=FILLET_N)
        .map(|k| match k {
            0 => (WALL + FILLET_R, FLOOR),
            k if k == FILLET_N => (WALL, FLOOR + FILLET_R),
            k => {
                let phi = (270.0 - 90.0 * k as f64 / FILLET_N as f64).to_radians();
                (WALL + FILLET_R + FILLET_R * phi.cos(), FLOOR + FILLET_R + FILLET_R * phi.sin())
            }
        })
        .collect()
}

/// Extruded along Y over [-10, 10]: a 20 x 20 boss Z [0, 10] on a plate
/// Z [-5, 0] that runs out to x 30, an R3 fillet between the boss's +x
/// wall and the plate top. One closed, outward-wound shell.
fn part() -> Mesh {
    let mut prof: Vec<(f64, f64)> = vec![(-10.0, -5.0), (WALL, -5.0), (WALL + FILLET_R, -5.0), (30.0, -5.0), (30.0, FLOOR)];
    prof.extend(fillet());
    prof.extend([(WALL, TOP), (-10.0, TOP), (-10.0, FLOOR + FILLET_R), (-10.0, FLOOR)]);
    let (y0, y1) = (-10.0, 10.0);
    let mut f: Vec<Triangle> = Vec::new();
    for k in 0..prof.len() {
        let (a, b) = (prof[k], prof[(k + 1) % prof.len()]);
        let (a0, b0) = (Point3::new(a.0, y0, a.1), Point3::new(b.0, y0, b.1));
        let (a1, b1) = (Point3::new(a.0, y1, a.1), Point3::new(b.0, y1, b.1));
        f.push(Triangle::new(a0, b1, b0));
        f.push(Triangle::new(a0, a1, b1));
    }
    let mut tris: Vec<[(f64, f64); 3]> = Vec::new();
    let rect = |x0: f64, z0: f64, x1: f64, z1: f64, t: &mut Vec<[(f64, f64); 3]>| {
        t.push([(x0, z0), (x1, z0), (x1, z1)]);
        t.push([(x0, z0), (x1, z1), (x0, z1)]);
    };
    rect(-10.0, -5.0, WALL, FLOOR, &mut tris);
    rect(-10.0, FLOOR, WALL, FLOOR + FILLET_R, &mut tris);
    rect(-10.0, FLOOR + FILLET_R, WALL, TOP, &mut tris);
    rect(WALL, -5.0, WALL + FILLET_R, FLOOR, &mut tris);
    rect(WALL + FILLET_R, -5.0, 30.0, FLOOR, &mut tris);
    for w in fillet().windows(2) {
        tris.push([(WALL, FLOOR), w[0], w[1]]);
    }
    for [p, q, r] in tris {
        let at = |c: (f64, f64), y: f64| Point3::new(c.0, y, c.1);
        f.push(Triangle::new(at(p, y0), at(q, y0), at(r, y0)));
        f.push(Triangle::new(at(p, y1), at(r, y1), at(q, y1)));
    }
    Mesh::from_facets(f)
}

fn tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn contour_op() -> OpParams {
    OpParams::Contour {
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: Height::fixed(15.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 2.5,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    }
}

/// A whole-part Contour with `tool_name`, generated through the app: the
/// cached path and the warnings the app's verify (with the op's real tip)
/// attached.
fn generate_whole(tool_name: &str) -> (Toolpath, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part()));
    let loc = Location { pos: Point3::new(10.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 50.0, dz: 15.0 }, loc).expect("stock"));
    h.execute(&world, AddTool::new(&world, tool_name, tool(tool_name)).expect("tool"));
    let op = CreateOperation::new(&world, "C1", tool_name, SrcRef::Entity("part".into()), contour_op());
    h.execute(&world, op.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp.path.clone(), tp.warnings.clone())
}

/// The Z of every level feed pass, descending.
fn levels(path: &Toolpath) -> Vec<f64> {
    let mut zs: Vec<f64> =
        path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9).map(|m| m.to.z).collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    zs
}

#[test]
fn a_whole_part_contour_past_a_filleted_foot_verifies_clean_with_its_real_tip() {
    for name in [BULL, FLAT] {
        let (path, warns) = generate_whole(name);
        assert!(!path.moves.is_empty(), "{name}: {:?}", path.notes);
        // The boss ring ends at the fillet's foot (Z 3), and the whole-model
        // contour goes on under it, around the wider sections, to Bottom Z.
        let zs = levels(&path);
        assert!(zs.iter().any(|&z| (z - (FLOOR + FILLET_R)).abs() < 1e-9), "{name}: foot level in {zs:?}");
        assert!(zs.iter().any(|&z| z < FLOOR + FILLET_R - 1e-6), "{name}: passes under the foot in {zs:?}");
        assert_eq!(zs.last().copied(), Some(FLOOR), "{name}: down to Bottom Z in {zs:?}");
        // The app's own verdict (the op's real tip for the bull nose) finds
        // no gouge on the generated path.
        assert!(!warns.iter().any(|w| matches!(w, Warning::Gouge { .. })), "{name}: {warns:?}");
    }
}
