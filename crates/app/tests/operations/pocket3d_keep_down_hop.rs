//! #9407: 3D Pocket with level link Keep down and an Arc transition or entry
//! posts clean and stops every hop rapid at `plunge_height` over the floor
//! above, feeding down the rest of the way in `G01`.
//!
//! Gate map (#9407): covers app::operation (generate, Pocket3D), app::posting,
//! motion::machining3d (level_ctx, descent, descent_retry), sim::verify.
//!
//! Provenance: stepped pocket fixture from `machining3d::interlevel_descent`
//! and #9407; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{OpParams, OpStatus, OpType, SrcRef, seed_params, status_of};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};
use camcraft_motion::links::Link;

fn box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let mut t = Vec::with_capacity(12);
    for q in [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)] {
        t.extend(q);
    }
    t
}

fn stepped_pocket_mesh() -> Mesh {
    let mut tris = box_tris([-7.2, -5.2, 0.0], [7.2, 5.2, 4.0]);
    tris.extend(box_tris([5.6, -5.2, 4.0], [7.2, 5.2, 8.0]));
    tris.extend(box_tris([-7.2, -5.2, 4.0], [-5.8, 5.2, 6.6]));
    Mesh::from_facets(tris)
}

fn parse_word(line: &str, key: char) -> Option<f64> {
    line.split_whitespace()
        .find_map(|tok| tok.strip_prefix(key).and_then(|num| num.parse::<f64>().ok()))
}

#[test]
fn pocket3d_keep_down_arc_transition_posts_and_stops_hop_rapids_at_plunge_height() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", stepped_pocket_mesh()));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 14.4, dy: 10.4, dz: 12.0 }, Location::default()).expect("stock"),
    );
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
    tool.diameter = 6.35;
    tool.corner_r = 0.0;
    tool.flute_len = 25.0;
    tool.shank_d = 6.35;
    let tool_name = "EM-635";
    h.execute(&world, AddTool::new(&world, tool_name, Tool { center_cutting: true, ..tool }).expect("tool"));

    let mut params = seed_params(OpType::Pocket3D.ordinal());
    let OpParams::Pocket3D {
        strategy,
        stepover,
        stock_to_leave,
        stepdown,
        entry,
        helix_radius,
        optimal_load,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        links,
        ..
    } = &mut params
    else {
        unreachable!("Pocket3D seed");
    };
    *strategy = PocketStrategy::OffsetRings;
    *stepover = 0.6;
    *stock_to_leave = 0.15;
    *stepdown = 0.7;
    *entry = Entry3D::Helix;
    *helix_radius = 1.27;
    *optimal_load = 0.15;
    *clearance_z = camcraft_app::operation::Height::fixed(22.0);
    *retract_z = Some(camcraft_app::operation::Height::fixed(17.0));
    *top_z = camcraft_app::operation::Height::fixed(12.0);
    *bottom_z = camcraft_app::operation::Height::fixed(4.0);
    links.level = Link::KeepDown;
    links.transition = Some(Entry3D::Arc);
    links.approach.helix_pitch = 0.4;
    links.approach.plunge_height = 2.0;

    h.execute(&world, CreateOperation::new(&world, "P3D", tool_name, SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P3D").expect("generate"));
    let e = model::find_by_name(&world, "P3D").expect("op");
    assert_eq!(status_of(&world, &e), OpStatus::Ok);

    let gcode = posting::post_setup_unwritten(&world).expect("the 3D Pocket job must post clean").program;
    let mut modal_rapid = true;
    let mut cur_z = 22.0_f64;
    let mut lowest_cut_z = 12.0_f64;
    let mut saw_keep_down_hop_plunge = false;
    for raw in gcode.lines() {
        let line = raw.trim();
        if line.contains("G28") || line.contains("G53") || line.contains("G91") {
            continue;
        }
        if line.contains("G00") || line.split_whitespace().any(|t| t == "G0") {
            modal_rapid = true;
        } else if line.contains("G01") || line.contains("G02") || line.contains("G03") {
            modal_rapid = false;
        }
        if let Some(z) = parse_word(line, 'Z') {
            if modal_rapid && z < cur_z - 1e-6 {
                let min_rapid = (lowest_cut_z + 2.0).min(17.0);
                assert!(
                    z >= min_rapid - 1e-3,
                    "posted G00 Z{z:.3} fell below margin {min_rapid:.3} over floor {lowest_cut_z:.3} on line: {line}"
                );
            } else if !modal_rapid {
                if (cur_z - (lowest_cut_z + 2.0)).abs() < 1e-3 && (z - lowest_cut_z).abs() < 1e-3 {
                    saw_keep_down_hop_plunge = true;
                }
                lowest_cut_z = lowest_cut_z.min(z);
            }
            cur_z = z;
        }
    }
    assert!(saw_keep_down_hop_plunge, "expected posted G01 plunge from rapid margin after hop");
}
