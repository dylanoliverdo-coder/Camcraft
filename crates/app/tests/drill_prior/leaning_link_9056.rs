//! #9056: a Multi-Axis Contour on the lower edges of two opposite 30 degree
//! chamfers, in uncut stock that stands 5 mm over the part. The ball leans 60
//! degrees out of the block on each edge, so its holder is beside the block on
//! each cut. The link to the second edge keeps the lean of the first one: with a
//! low Retract its tip rides 3 mm over the stock and the rim of its holder goes
//! 4 mm into it. Verify must name the link. A high Retract, a small holder and
//! stock that a Face ahead took off leave it clear.
//!
//! On two edges that meet at a corner of a frustum the pose turns in two letters
//! at the end of the link. That swing is read too: over the faced ground, or with
//! a small holder over the raw stock, the job posts.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a chamfered
//! 40 x 40 x 25 part in a 40 x 40 x 30 block); no vendor material.
//!
//! Gate map (#9056): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack_lean), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;

const PART_TOP: f64 = 25.0;
/// Half the width of the part's flat top; the chamfers run from it to X 20.
const FLAT: f64 = 12.0;

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

/// The height of the chamfers' lower edges: 8 mm out and 4.5 mm down, 29.4 degrees.
/// The mesh holds these numbers exactly, so an edge ends on the surface.
const EDGE_Z: f64 = 20.5;

/// The part: its section in XZ, a convex ring, run along Y from -20 to 20.
fn part() -> Mesh {
    let e = EDGE_Z;
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, e), (FLAT, PART_TOP), (-FLAT, PART_TOP), (-20.0, e)];
    let p = |k: usize, y: f64| Point3::new(ring[k % 6].0, y, ring[k % 6].1);
    let mut f = Vec::new();
    for k in 0..6 {
        f.push(Triangle::new(p(k, -20.0), p(k + 1, 20.0), p(k + 1, -20.0)));
        f.push(Triangle::new(p(k, -20.0), p(k, 20.0), p(k + 1, 20.0)));
    }
    for k in 1..5 {
        f.push(Triangle::new(p(0, -20.0), p(k, -20.0), p(k + 1, -20.0)));
        f.push(Triangle::new(p(0, 20.0), p(k + 1, 20.0), p(k, 20.0)));
    }
    Mesh::from_facets(f)
}

/// The part with the same chamfer on each of its four sides.
fn frustum() -> Mesh {
    let ring = |r: f64, z: f64| [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| Point3::new(x, y, z));
    let rings = [ring(20.0, 0.0), ring(20.0, EDGE_Z), ring(FLAT, PART_TOP)];
    let mut f = Vec::new();
    for w in rings.windows(2) {
        for k in 0..4 {
            let (a, b, c, d) = (w[0][k], w[0][(k + 1) % 4], w[1][(k + 1) % 4], w[1][k]);
            f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        }
    }
    let ([a, b, c, d], [e, g, h, i]) = (rings[0], rings[2]);
    f.extend([Triangle::new(a, c, b), Triangle::new(a, d, c), Triangle::new(e, g, h), Triangle::new(e, h, i)]);
    Mesh::from_facets(f)
}

/// The lower edges of two chamfers, each named by its coordinate (X 0, Y 1) and the value there.
fn two_edges(world: &flecs_ecs::prelude::World, sides: [(usize, f64); 2]) -> SrcRef {
    let part = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &part).expect("features");
    let side = |(axis, v): (usize, f64)| {
        let on = |p: &[f64; 3]| (p[2] - EDGE_Z).abs() < 1e-6 && (p[axis] - v).abs() < 1e-6;
        let c = feature::chains(&f).into_iter().find(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        });
        GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.expect("a chamfer edge").id) }
    };
    SrcRef::Selection(sides.map(side).to_vec())
}

fn contour(retract: f64) -> OpParams {
    OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(retract)),
        top_z: Height::fixed(EDGE_Z + 1.0),
        bottom_z: Height::fixed(EDGE_Z - 1.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 75.0,
        shank_avoid: false,
        picks: Default::default(),
    }
}

/// What a job gives.
struct Done {
    /// The rapids that verify names for the shank or the holder.
    rapids: Vec<usize>,
    /// The cuts that verify names, of each law.
    cuts: Vec<Warning>,
    /// The rapid from edge to edge.
    link: usize,
    posted: Result<(), String>,
}

/// Mill the `sides` of `mesh` with a holder of `holder_d` from 12 mm over the tip,
/// hopping at `retract`, with or without a Face down to the part ahead: the moves,
/// what verify names, and what the post says.
/// The same contour runs one time for each of `ops`, and the last one is read.
fn job(mesh: Mesh, sides: [(usize, f64); 2], holder_d: f64, retract: f64, faced: bool, ops: &[&str]) -> (Vec<Move>, Vec<Warning>, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
    // The post refuses a tilted move on a machine that does not tilt.
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    // The stock stands 9.5 mm over the tip on a cut: less than the flutes.
    let ball = Tool { flute_len: 10.0, shank_d: 6.0, shank_len: 2.0, holder_d, holder_len: 25.0, ..catalog_tool("BN-0600") };
    for (name, tool) in [("Ball", ball), ("Mill", catalog_tool("EM-1200-2FL"))] {
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let mut add = |name: &str, tool: &str, src: SrcRef, params: OpParams| {
        h.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        h.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    if faced {
        add("Face", "Mill", SrcRef::Entity("part".into()), super::face(PART_TOP));
    }
    for name in ops {
        add(name, "Ball", two_edges(&world, sides), contour(retract));
    }
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, ops[ops.len() - 1]).expect("op")).expect("path");
    let posted = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}"));
    (tp.path.moves.clone(), tp.warnings.clone(), posted)
}

/// [`job`] on the two opposite edges, at X -20 and X 20.
fn run(holder_d: f64, retract: f64, faced: bool) -> Done {
    run_last(holder_d, retract, faced, &["Edges"])
}

/// [`run`] for the last of `ops`.
fn run_last(holder_d: f64, retract: f64, faced: bool, ops: &[&str]) -> Done {
    let (moves, warnings, posted) = job(part(), [(0, -20.0), (0, 20.0)], holder_d, retract, faced, ops);
    let link = moves.iter().position(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 30.0).expect("a link");
    let m = &moves[link];
    assert!((m.from.z - retract).abs() < 1e-9 && (m.to.z - retract).abs() < 1e-9, "the link rides at Retract: {m:?}");
    assert!(m.axis.is_some_and(|a| a[0] < -0.86 && a[2] < 0.51), "the link leans 60 degrees out of the first edge: {m:?}");
    let rapid = |w: &Warning| match *w {
        Warning::ShankHit { at, part: false, .. } if moves[at].kind == MoveKind::Rapid => Some(at),
        _ => None,
    };
    Done {
        rapids: warnings.iter().filter_map(rapid).collect(),
        cuts: warnings.iter().copied().filter(|w| rapid(w).is_none()).collect(),
        link,
        posted,
    }
}

/// The link, and the swing of the pose at its end, which starts in the stock.
#[test]
fn a_leaning_link_with_its_holder_in_the_stock_is_named_and_holds_the_post() {
    let done = run(30.0, 33.0, false);
    assert_eq!(done.rapids, vec![done.link, done.link + 1]);
    let refusal = done.posted.expect_err("the post");
    assert!(refusal.contains(&format!("shank/holder at move {}", done.link)), "{refusal}");
}

#[test]
fn a_leaning_link_that_clears_the_stock_is_not_named() {
    assert_eq!(run(30.0, 45.0, false).rapids, Vec::<usize>::new(), "a high Retract");
    assert_eq!(run(12.0, 33.0, false).rapids, Vec::<usize>::new(), "a small holder");
    assert_eq!(run(30.0, 33.0, true).rapids, Vec::<usize>::new(), "the stock faced off ahead");
}

/// Two edges that meet at a corner: the pose turns from out of the -Y side to out
/// of the -X side, in both letters. The lean is 60 degrees at most and the tip is
/// at Z 33, so the lowest rim is 33 + 12 cos 60 - R sin 60: Z 26.0 over ground
/// faced to Z 25, and Z 30.3 over raw stock at Z 30.
#[test]
fn a_turn_round_a_corner_over_air_posts() {
    for (holder_d, faced) in [(30.0, true), (20.0, false)] {
        let (moves, warnings, posted) = job(frustum(), [(1, -20.0), (0, -20.0)], holder_d, 33.0, faced, &["Edges"]);
        let turns = |w: &[Move]| w[1].kind == MoveKind::Rapid && w[0].axis != w[1].axis && w.iter().all(|m| m.axis.is_some_and(|a| a[2] < 0.51));
        assert!(moves.windows(2).any(turns), "a rapid turns from lean to lean");
        assert_eq!(warnings, vec![], "holder {holder_d}, faced {faced}");
        assert_eq!(posted, Ok(()), "holder {holder_d}, faced {faced}");
    }
}

/// What the post gate said of this job before #9056: law (c3) reads the whole
/// turn from edge to edge on the second plunge, whatever the link does, and
/// refuses it. So the link was held by a finding on a different move.
///
/// #9395 reads the lift up Z out of each edge too. The ball lies 60 degrees over
/// and cut the block up to Z 23.2 beside its wall, and 0.4 mm of raw block stands
/// over it to Z 30. Since #9418 the ball first goes back along its axis at feed, so
/// each lift starts beside the block and is clear.
#[test]
fn the_turn_to_the_second_edge_holds_this_job_with_a_clear_link_too() {
    let done = run(12.0, 45.0, false);
    let plunge = done.link + 2;
    assert_eq!((done.rapids, done.cuts), (vec![], vec![Warning::SweepHit { at: plunge, part: true }]));
    assert!(done.posted.is_err());
}

/// #9395: the ball rides at Z29.5 on the link, over a block that a Face took
/// from Z30 to Z25. A leaning operation ahead hides no cut of that Face.
#[test]
fn a_second_leaning_operation_still_reads_the_face_ahead_of_both() {
    let link = |faced: bool, ops: &[&str]| {
        let done = run_last(12.0, 31.0, faced, ops);
        let named = |w: &&Warning| matches!(**w, Warning::RapidInStock { at } if at == done.link || at == done.link + 1);
        done.cuts.iter().filter(named).count() + done.rapids.len()
    };
    assert_eq!(link(false, &["Edges"]), 2, "the raw block");
    assert_eq!(link(false, &["Edges", "Edges2"]), 2, "the raw block, and no upright cut ahead");
    assert_eq!(link(true, &["Edges"]), 0, "the Face ahead");
    assert_eq!(link(true, &["Edges", "Edges2"]), 0, "the Face ahead of the two");
}

/// #9769: a 30 x 30 x 25 mm chamfered block (lower edge at Z 20.381, flat top
/// +-7 at Z 25) in a 36 x 36 x 25 mm stock block.
fn chamfered_block_9769() -> Mesh {
    let ring = |r: f64, z: f64| [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| Point3::new(x, y, z));
    let rings = [ring(15.0, 0.0), ring(15.0, 20.381), ring(7.0, 25.0)];
    let mut f = Vec::new();
    for w in rings.windows(2) {
        for k in 0..4 {
            let (a, b, c, d) = (w[0][k], w[0][(k + 1) % 4], w[1][(k + 1) % 4], w[1][k]);
            f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        }
    }
    let ([a, b, c, d], [e, g, h, i]) = (rings[0], rings[2]);
    f.extend([Triangle::new(a, c, b), Triangle::new(a, d, c), Triangle::new(e, g, h), Triangle::new(e, h, i)]);
    Mesh::from_facets(f)
}

fn job_9769(holder_d: f64) -> (Vec<Move>, Vec<Warning>, usize) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 36.0, dy: 36.0, dz: 25.0 }, Default::default()).expect("stock"));
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    let ball = Tool { flute_len: 10.0, shank_d: 6.0, shank_len: 15.0, holder_d, holder_len: 25.0, ..catalog_tool("BN-0600") };
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", chamfered_block_9769()));

    let part = model::find_by_name(&world, "part").expect("part");
    let feats = model::features_of(&world, &part).expect("features");
    let side = |x: f64| {
        let on = |p: &[f64; 3]| (p[2] - 20.381).abs() < 1e-6 && (p[0] - x).abs() < 1e-6;
        let c = feature::chains(&feats).into_iter().find(|c| {
            let pts = feature::chain_points(&feats, c);
            pts.len() >= 2 && pts.iter().all(on)
        });
        GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.expect("chamfer edge").id) }
    };
    let src = SrcRef::Selection(vec![side(-15.0), side(15.0)]);
    let params = OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(63.0),
        retract_z: Some(Height::fixed(33.0)),
        top_z: Height::fixed(21.381),
        bottom_z: Height::fixed(19.381),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 10.0,
        lag_deg: 0.0,
        max_tilt_deg: 75.0,
        shank_avoid: false,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Edges", "Ball", src, params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Edges").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Edges").expect("op")).expect("path");
    let turn_rapid = tp
        .path
        .moves
        .windows(2)
        .position(|w| w[1].kind == MoveKind::Rapid && w[0].axis != w[1].axis)
        .map(|i| i + 1)
        .expect("turning rapid between edges");
    (tp.path.moves.clone(), tp.warnings.clone(), turn_rapid)
}

/// #9769: a leaning cut removes only what its tilted cutter sweeps, not a
/// vertical disc over its tip. A rapid turning with a 50 mm holder stands
/// inside uncut stock over that cut and must carry a `ShankHit`.
#[test]
fn a_turn_in_metal_that_a_leaning_cut_left_stays_held() {
    let (moves, warnings, turn_rapid) = job_9769(50.0);
    let rapid_hits: Vec<usize> = warnings
        .iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, part: false, .. } if moves[at].kind == MoveKind::Rapid => Some(at),
            _ => None,
        })
        .collect();
    assert!(rapid_hits.contains(&turn_rapid), "expected ShankHit on turning rapid {turn_rapid}, got {warnings:?}");

    let (_, warnings_small, _) = job_9769(20.0);
    assert!(
        warnings_small.iter().all(|w| !matches!(w, Warning::ShankHit { .. })),
        "20 mm holder should carry no ShankHit: {warnings_small:?}",
    );
}
