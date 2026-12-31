//! #9822: a Trace or an Engrave of a face or an edge of a part, with raw stock over the part. One level is 23 mm deep on 8 mm of
//! flute. The neck went through the raw stock over the flutes with no finding, and the program posted. The rows are the table of the
//! issue. The clear marks (a bare face, a mark beside a wall, a ride along an edge) still post.
//!
//! Provenance: the job of the issue, our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9822): covers sim::verify (kerf_reach, wide_reach, reach, kerf_stock_top, stock_top_shell), app::operation
//! (generate's mode, mark_law), app::posting (the gate).

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature};
use camcraft_app::operation::{EdgeFollow, EdgeFollowSide, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

type Verdict = (usize, Result<(), String>);

/// What the operation follows.
#[derive(Clone, Copy, Debug)]
enum Pick {
    /// The top face of the plate.
    Face,
    /// One long top edge of the plate, 4 mm to the side and 1 mm under it.
    Edge,
}

/// The stock of the setup.
#[derive(Clone, Copy, Debug)]
enum Blank {
    /// No stock is set up.
    Absent,
    /// A block of 100 x 40 with its top at this Z.
    Block(f64),
    /// The part itself: a finished casting.
    Part,
}

#[derive(Clone, Copy)]
struct Row<'a> {
    kind: OpType,
    pick: Pick,
    /// The boxes of the part. The first one is the plate.
    part: &'a [[f64; 6]],
    blank: Blank,
    shank_d: f64,
    flute_len: f64,
    top: f64,
    bottom: f64,
    stepdown: f64,
    /// The Cut Z of a Face of the block that runs first.
    faced: Option<f64>,
}

const PLATE: [f64; 6] = [-12.0, -8.0, 0.0, 12.0, 8.0, 8.0];
const TOWER: [f64; 6] = [30.0, -8.0, 0.0, 40.0, 8.0, 30.0];

/// The steps of the issue with a neck of 4 mm.
const STEPS: Row<'static> = Row {
    kind: OpType::Trace,
    pick: Pick::Face,
    part: &[PLATE, TOWER],
    blank: Blank::Block(30.0),
    shank_d: 4.0,
    flute_len: 8.0,
    top: 30.0,
    bottom: 7.0,
    stepdown: 23.0,
    faced: None,
};

fn boxes(of: &[[f64; 6]]) -> Mesh {
    let facets: Vec<Triangle> =
        of.iter().flat_map(|b| cube(Point3::new(b[0], b[1], b[2]), Point3::new(b[3], b[4], b[5])).facets.to_vec()).collect();
    Mesh::from_facets(facets)
}

fn params(row: &Row) -> OpParams {
    let mut p = seed_params(row.kind.ordinal());
    let (OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }
    | OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }) = &mut p
    else {
        panic!("a Trace or an Engrave");
    };
    (*clearance_z, *retract_z) = (Height::fixed(60.0), Some(Height::fixed(45.0)));
    (*top_z, *bottom_z, *stepdown) = (Height::fixed(row.top), Height::fixed(row.bottom), row.stepdown);
    if let (OpParams::Trace { edge, .. }, Pick::Edge) = (&mut p, row.pick) {
        *edge = Some(EdgeFollow { radial: 4.0, depth: 1.0, side: EdgeFollowSide::Right, keep: None });
    }
    p
}

fn picked(world: &World, pick: Pick) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let feature = match pick {
        Pick::Face => FeatureSel::Face(f.faces.iter().find(|f| f.normal[2] > 0.999 && (f.offset - 8.0).abs() < 1e-6).expect("the top face").id),
        Pick::Edge => {
            let long = |p: &[[f64; 3]]| p.len() >= 2 && p.iter().all(|q| (q[2] - 8.0).abs() < 1e-6 && (q[1] + 8.0).abs() < 1e-6);
            FeatureSel::Chain(feature::chains(&f).into_iter().find(|c| !c.closed && long(&feature::chain_points(&f, c))).expect("the edge").id)
        }
    };
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature }])
}

/// The shank findings of the row, and what the post says.
fn run(row: &Row) -> Verdict {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", boxes(row.part)));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let shape = match row.blank {
        Blank::Absent => None,
        Blank::Block(top) => Some(StockShape::Box { dx: 100.0, dy: 40.0, dz: top }),
        Blank::Part => Some(StockShape::FromModel { source: "part".into() }),
    };
    if let Some(shape) = shape {
        h.execute(&world, SetStock::new(&world, shape, Default::default()).expect("stock"));
    }
    let of = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    let mill = Tool { flute_len: row.flute_len, shank_d: row.shank_d, shank_len: 30.0, ..of("EM-0600-4FL") };
    h.execute(&world, AddTool::new(&world, "Mill", mill).expect("tool"));
    h.execute(&world, AddTool::new(&world, "Wide", of("EM-1200-2FL")).expect("tool"));
    let mut add = |name: &str, tool: &str, src: SrcRef, p: OpParams| {
        h.execute(&world, CreateOperation::new(&world, name, tool, src, p).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    };
    if let Some(floor) = row.faced {
        let mut p = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { clearance_z, top_z, cut_z, stepdown, .. } = &mut p {
            (*clearance_z, *top_z, *cut_z, *stepdown) = (Height::fixed(60.0), Some(Height::fixed(30.0)), Height::fixed(floor), Some(5.0));
        }
        add("Ahead", "Wide", SrcRef::Stock, p);
    }
    add("Op", "Mill", picked(&world, row.pick), params(row));
    let e = model::find_by_name(&world, "Op").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("path").warnings.clone();
    let shank = warns.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count();
    (shank, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

fn held(name: &str, row: &Row) {
    let (shank, posted) = run(row);
    assert!(shank > 0, "{name}: no shank finding");
    let refusal = posted.expect_err(name);
    assert!(refusal.contains("shank/holder at move") && refusal.contains("collides with the uncut stock"), "{name}: {refusal}");
}

fn clear(name: &str, row: &Row) {
    assert_eq!(run(row), (0, Ok(())), "{name}");
}

#[test]
fn a_stack_in_raw_stock_over_a_face_holds_the_post() {
    for shank_d in [4.0, 6.0, 10.0] {
        for kind in [OpType::Trace, OpType::Engrave] {
            held(&format!("{kind:?}, one level, shank {shank_d}"), &Row { kind, shank_d, ..STEPS });
        }
    }
    held("levels of 10", &Row { stepdown: 10.0, ..STEPS });
}

/// The levels of an edge follow start at its edge, so a small `stepdown` does not open the stock over it.
#[test]
fn a_stack_in_raw_stock_beside_an_edge_holds_the_post() {
    for shank_d in [4.0, 6.0, 10.0] {
        held(&format!("one level, shank {shank_d}"), &Row { pick: Pick::Edge, shank_d, ..STEPS });
    }
    held("stepdown 5", &Row { pick: Pick::Edge, stepdown: 5.0, ..STEPS });
}

#[test]
fn a_block_that_is_not_faced_deep_enough_holds_the_post() {
    held("faced to Z22", &Row { part: &[PLATE], faced: Some(22.0), ..STEPS });
}

#[test]
fn a_clear_cut_under_raw_stock_posts() {
    for kind in [OpType::Trace, OpType::Engrave] {
        clear(&format!("{kind:?}, levels of 5"), &Row { kind, stepdown: 5.0, ..STEPS });
        clear(&format!("{kind:?}, 24 mm of flute"), &Row { kind, flute_len: 24.0, ..STEPS });
    }
    clear("the edge, 24 mm of flute", &Row { pick: Pick::Edge, flute_len: 24.0, ..STEPS });
}

/// The program ahead made the face bare: the raw block is not there any more.
#[test]
fn a_mark_on_a_bare_face_posts() {
    for kind in [OpType::Trace, OpType::Engrave] {
        for shank_d in [4.0, 10.0] {
            let row = Row { kind, shank_d, part: &[PLATE], faced: Some(8.0), top: 8.0, bottom: 7.5, stepdown: 1.0, ..STEPS };
            clear(&format!("{kind:?}, shank {shank_d}"), &row);
        }
    }
}

/// A finished part, and a block that ends 0.5 mm over it.
#[test]
fn a_mark_and_an_edge_of_a_finished_part_post() {
    for blank in [Blank::Part, Blank::Block(8.5)] {
        for shank_d in [4.0, 10.0] {
            let row = Row { part: &[PLATE], blank, shank_d, top: 8.5, bottom: 7.5, stepdown: 1.0, ..STEPS };
            clear(&format!("{blank:?}, a face, shank {shank_d}"), &row);
            clear(&format!("{blank:?}, an edge, shank {shank_d}"), &Row { pick: Pick::Edge, bottom: 7.0, ..row });
        }
    }
}

/// A mark round the face of a finished plate with a wall beside it. The stock is the part, and it has more than one shell: the wall
/// stands apart from the plate, or a foot joins the two and overlaps them.
#[test]
fn a_clear_mark_beside_a_wall_posts() {
    let foot = [-20.0, -7.0, 1.0, 38.0, 7.0, 5.0];
    for part in [&[PLATE, TOWER][..], &[PLATE, TOWER, foot][..]] {
        for shank_d in [4.0, 10.0, 20.0] {
            let row = Row { part, blank: Blank::Part, shank_d, bottom: 7.5, ..STEPS };
            clear(&format!("{} boxes, shank {shank_d}", part.len()), &row);
        }
    }
}

/// The rub test: the wall is 4 mm from the ride, and the shank reaches 1 mm into it.
#[test]
fn a_shank_in_a_wall_beside_the_face_holds_the_post() {
    let near = [16.0, -8.0, 0.0, 26.0, 8.0, 30.0];
    let row = Row { part: &[PLATE, near], blank: Blank::Part, bottom: 7.5, ..STEPS };
    clear("shank 6", &Row { shank_d: 6.0, ..row });
    let (shank, posted) = run(&Row { shank_d: 10.0, ..row });
    assert!(shank > 0);
    assert!(posted.expect_err("held").contains("shank/holder at move"));
}

/// With no stock there is nothing to read over the part: the mark law keeps the verdict that it had.
#[test]
fn a_part_with_no_stock_keeps_the_mark_law() {
    assert_eq!(run(&Row { blank: Blank::Absent, ..STEPS }).0, 0);
}
