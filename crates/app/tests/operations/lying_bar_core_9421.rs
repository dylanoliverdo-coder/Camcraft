//! #9421: a ring link of a Circular over the thin core in its centre, on a round
//! bar that lies on its side. With a side of the mesh on top, the bar is 0.24 mm
//! (100 mm) or 0.72 mm (300 mm) higher than its mesh. A Retract between the two
//! takes the link through metal that only the true round shows.
//!
//! The test does not trust the law: it finds each link through standing metal from
//! the moves alone, and then reads the verdict and the post.
//!
//! Provenance: our own synthetic bars and catalog tools; no vendor material.
//!
//! Gate map (#9421): covers sim::verify (rapids, rapids_capsule, round_bar),
//! app::operation (generate), app::posting (the gate).

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle, quat_mul};
use camcraft_app::links::Link;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};

const TOOL: &str = "EM-0600-4FL";

/// The radius of the tool.
const R: f64 = 3.0;

/// How far `q` is from the way of `m`, seen from +Z. The arcs of this job are
/// rings about the centre and its leads; an arc is read as its whole circle, so a
/// core is never taken for thicker than it is.
fn off(m: &Move, q: Point2) -> f64 {
    if let Some(arc) = &m.arc {
        let ring = (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y);
        return ((q.x - arc.center.x).hypot(q.y - arc.center.y) - ring).abs();
    }
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((q.x - m.from.x) * dx + (q.y - m.from.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - m.from.x - dx * t).hypot(q.y - m.from.y - dy * t)
}

/// The rapids across that go at least 0.05 mm into metal of the core. The bar has
/// its axis along Y at X0 and lies on Z0.
fn through_metal(moves: &[Move], dia: f64, centre: Point2) -> Vec<usize> {
    let r = dia / 2.0;
    let grid: Vec<Point2> = (-60..=60).flat_map(|i| (-60..=60).map(move |k| (i, k))).map(|(i, k)| Point2::new(centre.x + f64::from(i) * 0.02, centre.y + f64::from(k) * 0.02)).collect();
    let hit = |(i, m): (usize, &Move)| {
        let tip = m.from.z.min(m.to.z);
        let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 0.1;
        let stands = |q: &Point2| {
            r + (r * r - q.x * q.x).sqrt() > tip + 0.05
                && off(m, *q) < R - 0.05
                // Each cut counts as 0.05 mm wider, so no burr is a core.
                && !moves[..i].iter().any(|c| c.kind != MoveKind::Rapid && c.from.z.min(c.to.z) <= tip && off(c, *q) < R + 0.05)
        };
        (m.kind == MoveKind::Rapid && across && grid.iter().any(stands)).then_some(i)
    };
    moves.iter().enumerate().filter_map(hit).collect()
}

/// The links through metal, the held rapids, and whether the job posts.
fn job(dia: f64, radius: f64, retract: f64) -> (Vec<usize>, Vec<usize>, bool) {
    let world = new_world();
    let mut h = History::default();
    let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
    let turn = quat_from_axis_angle(2, 5.625_f64.to_radians());
    let at = Location { pos: Point3::new(0.0, -60.0, dia / 2.0), rot: quat_mul(lay, turn) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: dia, height: 120.0 }, at).expect("stock"));
    let mill = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { flute_len: 25.0, center_cutting: true, ..mill }).expect("tool"));
    let centre = Point2::new(1.0, -1.0);
    let mut circ = operation::seed_params(OpType::Circular.ordinal());
    if let OpParams::Circular { center, radius: rad, vault, stepover, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, entry, links, .. } = &mut circ {
        (*center, *rad, *vault) = (centre, radius, false);
        (*stepover, *stepdown, *stock_to_leave) = (2.972, 6.0, 0.0);
        (*clearance_z, *retract_z) = (Height::fixed(dia + 20.0), Some(Height::fixed(dia - retract)));
        (*top_z, *bottom_z) = (Height::fixed(dia - 1.0), Height::fixed(dia - 4.0));
        *entry = Entry3D::Arc;
        (links.level, links.pass) = (Link::Clearance, Link::Retract);
        // The rapid down stops 0.1 mm over the true top, so only a link can go through metal.
        links.approach.plunge_height = 1.1;
        links.transition = None;
    }
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Stock, circ).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "C1").expect("op")).expect("path");
    let named = tp.warnings.iter().filter_map(|w| if let Warning::RapidInStock { at } = w { Some(*at) } else { None }).collect();
    (through_metal(&tp.path.moves, dia, centre), named, posting::post_setup_unwritten(&world).is_ok())
}

#[test]
fn a_ring_link_through_a_core_over_the_mesh_of_a_lying_bar_does_not_post() {
    let (mut seen, mut missed) = (0, Vec::new());
    for (dia, retracts) in [(100.0, [0.08, 0.16, 0.23]), (300.0, [0.1, 0.4, 0.7])] {
        for k in 0..12 {
            let radius = 6.08 + f64::from(k) * 0.04;
            for retract in retracts {
                let (metal, named, posts) = job(dia, radius, retract);
                seen += usize::from(!metal.is_empty());
                if posts && !metal.is_empty() || metal.iter().any(|i| !named.contains(i)) {
                    missed.push(format!("{dia} mm, radius {radius:.2}, {retract} mm under the top: metal {metal:?}, named {named:?}, posts {posts}"));
                }
            }
        }
    }
    assert!(seen >= 20, "{seen} jobs have a link through metal");
    assert!(missed.is_empty(), "{} of {seen} jobs with a link through metal are missed:\n{}", missed.len(), missed.join("\n"));
}

/// A Retract over the true top: the same links are in air, and the job posts.
#[test]
fn a_ring_link_over_the_true_top_posts() {
    for dia in [100.0, 300.0] {
        for radius in [6.12, 6.325, 6.5] {
            let (metal, named, posts) = job(dia, radius, -0.05);
            assert!(metal.is_empty() && named.is_empty() && posts, "{dia} mm, radius {radius}: metal {metal:?}, named {named:?}, posts {posts}");
        }
    }
}
