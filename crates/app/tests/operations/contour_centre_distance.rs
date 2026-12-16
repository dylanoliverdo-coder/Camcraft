//! #1929: pin the cutter-centre distance of 2D Contour across its app routes
//! (picked face, picked closed chain, plate with through hole, picked inner
//! ring, open boundary / Include boundary) to tool radius +/- 0.001 mm, and
//! prove that the post gate refuses a full-depth centreline Trace on a box
//! with `"post blocked - gouge"`.
//!
//! Provenance: original box, cylinder, and pierced-plate fixtures built from
//! first principles over public 2.5D contouring geometry; no vendor material.
//!
//! Gate map (#1929): covers app::operation (generate, contour_open, boundary,
//! mark_law), app::posting, motion::machining2d (contour, contour_auto,
//! contour_run_side), sim::verify.

use super::common::solid_part::{circle, plate, rect};
use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, cube, feature};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{
    self, AreaControls, BoundaryMode, BoundaryShape, ChainSide, ExtraBoundary, FeatureSel, GeoSel, Height,
    OpParams, OpenBoundary, SrcRef,
};
use camcraft_app::posting;
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0600-4FL";
const R: f64 = 3.0;
const DIST_TOL: f64 = 0.001;

fn world_with(mesh: Mesh, stock_xy: f64, dz: f64, pos: Point3) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let loc = Location { pos, ..Default::default() };
    let stock = SetStock::new(&world, StockShape::Box { dx: stock_xy, dy: stock_xy, dz }, loc).expect("stock");
    h.execute(&world, stock);
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("D6 tool");
    assert!((tool.diameter - 2.0 * R).abs() < 1e-9);
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    (world, h)
}

fn contour_params(top: f64, bottom: f64, side: Side) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(top + 10.0),
        retract_z: Height::fixed(top + 5.0),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: (top - bottom) * 0.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn run_contour(world: &World, h: &mut History, name: &str, src: SrcRef, side: Side, tag: &str) -> Toolpath {
    let create = CreateOperation::new(world, name, TOOL, src, contour_params(10.0, 0.0, side)).expect("create");
    h.execute(world, create);
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    let tp = model::toolpath_of(world, &e).expect("toolpath");
    assert!(tp.warnings.is_empty(), "{tag}: {:?}", tp.warnings);
    assert!(posting::post_setup_unwritten(world).is_ok(), "{tag}: posts clean");
    tp.path.clone()
}

fn contour_op(src: SrcRef, area: AreaControls) -> Operation {
    Operation {
        tool: TOOL.into(),
        src,
        params: contour_params(10.0, 0.0, Side::Auto),
        stamp: None,
        setup: None,
        area,
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// Distance from `p` to the boundary of axis-aligned rectangle `[x0, x1] x [y0, y1]`.
fn dist_to_rect(p: Point2, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    if (x0..=x1).contains(&p.x) && (y0..=y1).contains(&p.y) {
        (p.x - x0).min(x1 - p.x).min(p.y - y0).min(y1 - p.y)
    } else {
        let ox = if p.x < x0 { x0 - p.x } else if p.x > x1 { p.x - x1 } else { 0.0 };
        let oy = if p.y < y0 { y0 - p.y } else if p.y > y1 { p.y - y1 } else { 0.0 };
        ox.hypot(oy)
    }
}

/// Distance from `p` to straight segment `a..b` in XY.
fn dist_to_segment(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= 0.0 { 0.0 } else { ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2 }.clamp(0.0, 1.0);
    (p.x - (a.x + dx * t)).hypot(p.y - (a.y + dy * t))
}

/// Sampled cutting vertices (`m.from`, `m.to`, and arc points at `1e-4 mm`
/// chord sagitta) and chord midpoints for horizontal cutting feed moves below
/// `top_z`. When `skip_bore_link` is true, skips the single straight
/// `dive_link` move immediately after each vertical bore plunge (which walks
/// from the interior dive point out to the bore ring).
fn cutting_samples(path: &Toolpath, top_z: f64, skip_bore_link: bool) -> (Vec<Point2>, Vec<Point2>) {
    let (mut verts, mut mids) = (Vec::new(), Vec::new());
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind != MoveKind::Feed || m.to.z >= top_z - 1e-6 || (m.from.z - m.to.z).abs() > 1e-6 {
            continue;
        }
        if skip_bore_link && m.arc.is_none() && i > 0 && path.moves[i - 1].kind == MoveKind::Plunge {
            continue;
        }
        for (a, b) in m.chords(1e-4) {
            verts.push(a);
            verts.push(b);
            mids.push(Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)));
        }
    }
    (verts, mids)
}

/// Pin cutting-move distance to `R +/- 0.001 mm` on every cutting vertex and
/// arc sample, and pin chord midpoints within Clipper2's `5 um` round-join
/// sagitta (`geo2d::ARC_TOL_UNITS`) so no straight move can cut into the part.
fn assert_min_max_radius(samples: &(Vec<Point2>, Vec<Point2>), dist: impl Fn(Point2) -> f64, label: &str) {
    let (verts, mids) = samples;
    assert!(!verts.is_empty(), "{label}: expected cutting moves");
    let (mut min_d, mut max_d) = (f64::INFINITY, f64::NEG_INFINITY);
    for &p in verts {
        let d = dist(p);
        min_d = min_d.min(d);
        max_d = max_d.max(d);
    }
    assert!(
        (min_d - R).abs() <= DIST_TOL && (max_d - R).abs() <= DIST_TOL,
        "{label}: min={min_d:.6}, max={max_d:.6} (expected {R:.3} +/- {DIST_TOL:.3} mm)"
    );
    let (mut mid_min, mut mid_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for &p in mids {
        let d = dist(p);
        mid_min = mid_min.min(d);
        mid_max = mid_max.max(d);
    }
    assert!(
        mid_min >= R - 0.0055 && mid_max <= R + DIST_TOL,
        "{label}: midpoint min={mid_min:.6}, max={mid_max:.6} (expected [{:.4}, {:.4}] mm)",
        R - 0.0055,
        R + DIST_TOL
    );
}

fn top_face_sel(world: &World, z: f64) -> FeatureSel {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|fa| {
            fa.normal[2] > 0.99
                && fa.loops.iter().any(|l| {
                    l.kind == feature::LoopKind::Outer
                        && l.verts.iter().filter_map(|&v| f.verts.get(v as usize)).all(|p| (p[2] - z).abs() < 1e-6)
                })
        })
        .expect("top face")
        .id;
    FeatureSel::Face(id)
}

fn closed_circle_rim(world: &World, z: f64, radius: f64) -> FeatureSel {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = feature::chains(&f)
        .into_iter()
        .find(|c| {
            c.closed && {
                let pts = feature::chain_points(&f, c);
                !pts.is_empty()
                    && pts.iter().all(|q| (q[2] - z).abs() < 1e-6 && (q[0].hypot(q[1]) - radius).abs() < 0.05)
            }
        })
        .expect("closed circular rim chain")
        .id;
    FeatureSel::Chain(id)
}

fn rim_edge_on_y(world: &World, z: f64, y: f64) -> FeatureSel {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = feature::chains(&f)
        .into_iter()
        .find(|c| {
            !c.closed && {
                let pts = feature::chain_points(&f, c);
                pts.len() >= 2 && pts.iter().all(|q| (q[2] - z).abs() < 1e-6 && (q[1] - y).abs() < 1e-6)
            }
        })
        .expect("open rim edge")
        .id;
    FeatureSel::Chain(id)
}

fn plate_with_through_hole() -> Mesh {
    let mut f = Vec::new();
    plate(&rect(-30.0, -30.0, 30.0, 30.0), Some((&circle((0.0, 0.0), 10.0, 256), 0.0)), 0.0, 10.0, &mut f);
    Mesh::from_facets(f)
}

fn cylinder_boss() -> Mesh {
    let mut f = Vec::new();
    plate(&circle((0.0, 0.0), 20.0, 360), None, 0.0, 10.0, &mut f);
    Mesh::from_facets(f)
}

#[test]
fn picked_face_and_closed_chain_keep_all_cutting_moves_one_radius_from_part() {
    // 1. Picked face on a 40 x 40 x 10 box.
    let box_mesh = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0));
    let (world, mut h) = world_with(box_mesh, 70.0, 10.0, Point3::ZERO);
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: top_face_sel(&world, 10.0) }]);
    let path = run_contour(&world, &mut h, "Face", src, Side::Auto, "picked face");
    let samples = cutting_samples(&path, 10.0, false);
    assert!(
        samples.0.iter().chain(&samples.1).all(|p| p.x.abs() > 20.0 || p.y.abs() > 20.0),
        "picked face: every cut point stands outside the block"
    );
    assert_min_max_radius(&samples, |p| dist_to_rect(p, -20.0, -20.0, 20.0, 20.0), "picked face");

    // 2. Picked closed chain on a Ø40 x 10 cylinder.
    let (world, mut h) = world_with(cylinder_boss(), 70.0, 10.0, Point3::ZERO);
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: closed_circle_rim(&world, 10.0, 20.0) }]);
    let path = run_contour(&world, &mut h, "Chain", src, Side::Auto, "picked closed chain");
    let samples = cutting_samples(&path, 10.0, false);
    assert!(
        samples.0.iter().chain(&samples.1).all(|p| p.x.hypot(p.y) > 20.0),
        "picked closed chain: every cut point stands outside the cylinder"
    );
    assert_min_max_radius(&samples, |p| (p.x.hypot(p.y) - 20.0).abs(), "picked closed chain");
}

#[test]
fn plate_with_through_hole_offsets_outer_outside_hole_inside_and_picked_inner_inside() {
    // 1. Whole plate: outer ring one radius outside [-30, 30]^2, hole ring one radius inside R10 hole.
    let (world, mut h) = world_with(plate_with_through_hole(), 80.0, 10.0, Point3::ZERO);
    let path = run_contour(&world, &mut h, "Plate", SrcRef::Entity("part".into()), Side::Auto, "whole plate");
    let (verts, mids) = cutting_samples(&path, 10.0, false);
    let split = |pts: Vec<Point2>| {
        let (mut outer, mut hole) = (Vec::new(), Vec::new());
        for p in pts {
            if p.x.hypot(p.y) < 10.0 {
                hole.push(p);
            } else if p.x.abs() > 30.0 || p.y.abs() > 30.0 {
                outer.push(p);
            } else {
                panic!("cutting move entered solid plate wall at {p:?}");
            }
        }
        (outer, hole)
    };
    let (outer_v, hole_v) = split(verts);
    let (outer_m, hole_m) = split(mids);
    assert_min_max_radius(&(outer_v, outer_m), |p| dist_to_rect(p, -30.0, -30.0, 30.0, 30.0), "plate outer ring");
    assert_min_max_radius(&(hole_v, hole_m), |p| (10.0 - p.x.hypot(p.y)).abs(), "plate hole ring");

    // 2. Picked inner ring: Auto and Inside keep all moves inside the hole >= R from the wall,
    //    and every ring move sits one radius inside the R10 hole.
    for side in [Side::Auto, Side::Inside] {
        let (world, mut h) = world_with(plate_with_through_hole(), 80.0, 10.0, Point3::ZERO);
        let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: closed_circle_rim(&world, 10.0, 10.0) }]);
        let tag = format!("picked inner ring {side:?}");
        let path = run_contour(&world, &mut h, "Hole", src, side, &tag);
        let all = cutting_samples(&path, 10.0, false);
        assert!(
            all.0.iter().chain(&all.1).all(|p| p.x.hypot(p.y) <= 10.0 - R + DIST_TOL),
            "{tag}: every move (including bore dive link) stays at least one radius inside the hole"
        );
        let ring = cutting_samples(&path, 10.0, true);
        assert_min_max_radius(&ring, |p| (10.0 - p.x.hypot(p.y)).abs(), &tag);
    }
}

#[test]
fn open_boundary_and_include_boundary_edges_cut_one_radius_on_air_side() {
    let box_mesh = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0));
    let (world, _h) = world_with(box_mesh, 70.0, 10.0, Point3::ZERO);
    let top = top_face_sel(&world, 10.0);
    let north = rim_edge_on_y(&world, 10.0, 20.0);

    // 1. Open boundary route (contour_open.rs): edge cut one radius off on its air side (y > 20).
    let open_area = AreaControls {
        open: Some(OpenBoundary {
            picks: vec![GeoSel { entity: "part".into(), feature: north }],
            side: ChainSide::Outside,
        }),
        ..Default::default()
    };
    let (open_tp, open_warns) = operation::generate(
        &world,
        &contour_op(SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: top.clone() }]), open_area),
        "",
    )
    .expect("open boundary contour");
    assert!(open_warns.is_empty(), "open boundary warnings: {open_warns:?}");
    let open_samples = cutting_samples(&open_tp, 10.0, false);
    assert!(open_samples.0.iter().chain(&open_samples.1).all(|p| p.y > 20.0), "open boundary cuts on air side");
    assert_min_max_radius(
        &open_samples,
        |p| dist_to_segment(p, Point2::new(-20.0, 20.0), Point2::new(20.0, 20.0)),
        "contour_open air side",
    );

    // 2. Closed Include boundary on Contour: every cut stands one radius outside the included outline.
    let inc_area = AreaControls {
        extra: vec![ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Stock }],
        ..Default::default()
    };
    let (inc_tp, inc_warns) = operation::generate(
        &world,
        &contour_op(SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: top }]), inc_area),
        "",
    )
    .expect("include boundary contour");
    assert!(inc_warns.is_empty(), "include boundary warnings: {inc_warns:?}");
    let inc_samples = cutting_samples(&inc_tp, 10.0, false);
    assert!(
        inc_samples.0.iter().chain(&inc_samples.1).all(|p| p.x.abs() > 35.0 || p.y.abs() > 35.0),
        "include boundary cuts on air side"
    );
    assert_min_max_radius(&inc_samples, |p| dist_to_rect(p, -35.0, -35.0, 35.0, 35.0), "contour include boundary");
}

#[test]
fn a_full_depth_centreline_trace_on_a_box_is_blocked_by_the_post_gouge_gate() {
    let (world, mut h) = world_with(cube(Point3::ZERO, Point3::new(10.0, 10.0, 7.0)), 30.0, 7.0, Point3::new(5.0, 5.0, 0.0));
    let trace = OpParams::Trace {
        clearance_z: Height::fixed(15.0),
        retract_z: None,
        top_z: Height::fixed(7.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 7.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        tilt: None,
        picks: Default::default(),
        edge: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Trace1", TOOL, SrcRef::Entity("part".into()), trace).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Trace1").expect("generate"));
    let e = model::find_by_name(&world, "Trace1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("toolpath");
    let (pts, mids) = cutting_samples(&tp.path, 7.0, false);
    assert!(!pts.is_empty(), "trace emits cutting moves");
    let max_off = pts
        .iter()
        .chain(&mids)
        .map(|&p| dist_to_rect(p, 0.0, 0.0, 10.0, 10.0))
        .fold(0.0_f64, f64::max);
    assert!(max_off <= DIST_TOL, "trace centreline rides the box edge (max {max_off:.6} mm)");

    let out = std::env::temp_dir().join(format!("camcraft_1929_trace_gouge_{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let err = posting::post_setup(&world, &out).expect_err("full-depth centreline trace must be blocked");
    assert!(err.contains("post blocked - gouge"), "expected post blocked - gouge, got: {err}");
    assert!(!out.exists(), "blocked post must not write an NC file");
}
