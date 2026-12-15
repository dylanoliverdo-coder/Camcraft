//! #4303: the 2D Contour finish sequence through the app: radial bands on
//! a picked closed ring, feed inheritance, the refusals of the forms this
//! slice does not cut, the command door and the cache digest.
//! Provenance: issue #4204's research schedule; our own fixtures.
//!
//! Gate map: covers app::operation (generate, params digest), app::commands,
//! motion::machining2d (contour_finish), sim::verify.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature};
use camcraft_app::machining2d::{ContourFinish, Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// Half the hole's side, its floor, and the 10 mm end mill's radius.
const H: f64 = 10.0;
const FLOOR: f64 = 10.0;
const R: f64 = 5.0;
const TOOL: &str = "EM-1000-4FL";

/// 40 x 40 x [0, 20] with a 20 x 20 blind hole down to `FLOOR`.
fn block_with_hole() -> Mesh {
    let flip = |t: &Triangle| Triangle::new(t.a, t.c, t.b);
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let mut f = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0));
    f.extend(outer.facets[4..12].iter().cloned());
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let i = [(-H, -H), (H, -H), (H, H), (-H, H)];
    for k in 0..4 {
        let n = (k + 1) % 4;
        let p = |(x, y): (f64, f64)| Point3::new(x, y, 20.0);
        quad(p(o[k]), p(o[n]), p(i[n]), p(i[k]), &mut f);
    }
    let inner = cube(Point3::new(-H, -H, FLOOR), Point3::new(H, H, 20.0));
    f.extend(inner.facets[4..12].iter().map(flip));
    f.extend(outer.facets[0..2].iter().cloned());
    f.extend(inner.facets[0..2].iter().map(flip));
    Mesh::from_facets(f)
}

pub(super) fn world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", block_with_hole()));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    (world, h)
}

/// The hole's floor face: its ring is the hole's wall.
pub(super) fn hole(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("model");
    let f = model::features_of(world, &e).expect("features");
    let face = f
        .faces
        .iter()
        .filter(|face| face.normal[2] > 0.99)
        .find(|face| {
            face.loops.iter().filter(|l| l.kind == feature::LoopKind::Outer).any(|l| {
                l.verts.iter().filter_map(|&v| f.verts.get(v as usize)).all(|p| (p[2] - FLOOR).abs() < 1e-4)
            })
        })
        .expect("the floor face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }])
}

pub(super) fn contour(finish: Option<ContourFinish>, finish_feed: Option<f64>, tab_count: u32) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: Height::fixed(25.0),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(FLOOR),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Arc { radius: 1.0 },
        tolerance: 0.01,
        tab_count,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish,
        finish_feed,
        picks: Default::default(),
    }
}

pub(super) fn op(src: SrcRef, params: OpParams) -> Operation {
    Operation {
        tool: TOOL.into(),
        src,
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false, spindle_rpm: None,
    }
}

fn generate(world: &World, src: SrcRef, params: OpParams) -> Result<Toolpath, String> {
    match operation::generate(world, &op(src, params), "") {
        Ok((t, w)) => {
            let blocking: Vec<String> = w.iter().filter(|w| w.blocks_post()).map(ToString::to_string).collect();
            assert!(blocking.is_empty(), "verify blocks the path: {blocking:?}");
            Ok(t)
        }
        Err(e) => Err(e.to_string()),
    }
}

/// The distinct gaps from the hole's wall of the long wall feeds at the
/// floor level cut at `feed`, and how many such moves there are.
fn walls_at(path: &Toolpath, feed: f64) -> (Vec<f64>, usize) {
    let moves: Vec<_> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.feed == Some(feed))
        .filter(|m| (m.from.z - FLOOR).abs() < 1e-9 && (m.to.z - FLOOR).abs() < 1e-9)
        .filter(|m| (m.from.x - m.to.x).abs() > 5.0 || (m.from.y - m.to.y).abs() > 5.0)
        .collect();
    let mut gaps: Vec<f64> = moves.iter().map(|m| H - m.to.x.abs().max(m.to.y.abs())).collect();
    gaps.sort_by(f64::total_cmp);
    gaps.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    (gaps, moves.len())
}

#[test]
fn the_research_example_cuts_rough_finish_and_spring_bands() {
    let (world, _h) = world();
    let f = ContourFinish { allowance: 0.30, passes: 2, spring_passes: 1 };
    let path = generate(&world, hole(&world), contour(Some(f), Some(650.0), 0)).expect("bands");
    let (rough, _) = walls_at(&path, 1200.0);
    assert_eq!(rough.len(), 1, "one rough offset: {rough:?}");
    assert!((rough[0] - (R + 0.30)).abs() < 1e-6, "the rough wall stands at r + S + A: {rough:?}");
    let (fin, count) = walls_at(&path, 650.0);
    assert_eq!(fin.len(), 2, "two finishing offsets: {fin:?}");
    assert!((fin[0] - R).abs() < 1e-6 && (fin[1] - (R + 0.15)).abs() < 1e-6, "{fin:?}");
    // The final offset is cut by the last finishing pass and by the
    // spring pass: twice the moves of the middle finishing pass.
    let at = |gap: f64| {
        path.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.feed == Some(650.0))
            .filter(|m| (m.to.z - FLOOR).abs() < 1e-9 && (m.from.x - m.to.x).abs() + (m.from.y - m.to.y).abs() > 5.0)
            .filter(|m| (H - m.to.x.abs().max(m.to.y.abs()) - gap).abs() < 1e-6)
            .count()
    };
    assert_eq!(at(R), 2 * at(R + 0.15), "the spring pass repeats the final wall ({count} finish moves)");
    // The lead arcs ride the active wall feed of their band, never the
    // rough feed after the rough band.
    let first_finish = path.moves.iter().position(|m| m.feed == Some(650.0)).expect("a finish move");
    assert!(
        path.moves[first_finish..].iter().all(|m| m.feed.is_none_or(|v| v <= 650.0)),
        "a finishing or spring move runs faster than the finish feed"
    );
}

#[test]
fn the_finish_feed_follows_the_wall_feed_and_has_no_effect_alone() {
    let (world, _h) = world();
    let plain = generate(&world, hole(&world), contour(None, None, 0)).expect("plain");
    let fed = generate(&world, hole(&world), contour(None, Some(650.0), 0)).expect("override alone");
    assert_eq!(plain.moves, fed.moves, "a finish feed without a finish sequence changes no move");
    let f = ContourFinish { allowance: 0.0, passes: 2, spring_passes: 0 };
    let path = generate(&world, hole(&world), contour(Some(f), None, 0)).expect("zero allowance");
    let (gaps, count) = walls_at(&path, 1200.0);
    let (_, one) = walls_at(&plain, 1200.0);
    assert_eq!(gaps.len(), 1, "every band stands at S: {gaps:?}");
    assert_eq!(count, 3 * one, "a zero allowance keeps the rough and both finishing passes");
}

#[test]
fn forms_outside_this_slice_are_refused_by_name() {
    let (world, _h) = world();
    let f = Some(ContourFinish::DEFAULT);
    let err = generate(&world, hole(&world), contour(f, None, 2)).expect_err("tabs");
    assert!(err.contains("finish sequence") && err.contains("tabs"), "{err}");
    // #4308: a whole-model source takes the bands (contour_finish/whole_model.rs).
    // A rough band that the bore cannot hold refuses the operation.
    let f = ContourFinish { allowance: 6.0, passes: 1, spring_passes: 0 };
    let err = generate(&world, hole(&world), contour(Some(f), None, 0)).expect_err("rough band collapses");
    assert!(err.contains("rough band 1 of 2"), "{err}");
}

#[test]
fn the_command_door_refuses_bad_values_and_the_digest_moves() {
    let (world, mut h) = world();
    let bad = ContourFinish { allowance: 0.2, passes: 0, spring_passes: 0 };
    let err = CreateOperation::new(&world, "C1", TOOL, hole(&world), contour(Some(bad), None, 0)).err().expect("refused");
    assert!(err.to_string().contains("finishing passes must be 1 to 64, not 0"), "{err}");
    let err = CreateOperation::new(&world, "C1", TOOL, hole(&world), contour(None, Some(-5.0), 0)).err().expect("refused");
    assert!(err.to_string().contains("finish feed"), "{err}");
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, hole(&world), contour(None, None, 0)).expect("create"));
    let bad = ContourFinish { allowance: f64::NAN, passes: 1, spring_passes: 0 };
    let err = EditOperationParams::new(&world, "C1", contour(Some(bad), None, 0)).err().expect("refused");
    assert!(err.to_string().contains("finish allowance"), "{err}");

    let stamp = |p: OpParams| operation::current_stamp(&world, TOOL, &hole(&world), &p, "C1", None).expect("stamp");
    let f = ContourFinish::DEFAULT;
    let base = stamp(contour(None, None, 0));
    let mut seen = vec![base];
    for p in [
        contour(Some(f), None, 0),
        contour(Some(ContourFinish { allowance: 0.3, ..f }), None, 0),
        contour(Some(ContourFinish { passes: 2, ..f }), None, 0),
        contour(Some(ContourFinish { spring_passes: 1, ..f }), None, 0),
        contour(None, Some(650.0), 0),
        contour(Some(f), Some(650.0), 0),
    ] {
        let s = stamp(p);
        assert!(!seen.contains(&s), "a present finish field must move the digest");
        seen.push(s);
    }
    assert_eq!(stamp(contour(None, None, 0)), base, "the digest is stable");
}

#[path = "contour_finish/review_pins.rs"]
mod review_pins;
#[path = "contour_finish/open_runs.rs"]
mod open_runs;
#[path = "contour_finish/whole_model.rs"]
mod whole_model;
