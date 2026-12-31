//! #7133 acceptance: a bore probe whose touches cannot reach a wall.
//! The issue's case: a bore probe in a slot - the X touches' searches
//! end in air (the slot's end walls stand further out than the ball can
//! search) while the Y touches trip the side walls, and verify said
//! nothing: the stylus laws judge contacts, not reaches. A touch that
//! cannot trip is a blocking finding, and the post is held.
//!
//! Provenance: NIST RS274NGC G38.2 no-contact semantics and our own
//! design; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::probe_op::bore_touch_reach;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::probing::{probe_cycle, ProbeDir, ProbeMode, ProbeParams};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::probe_tool;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::posting;

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");

/// A 40 x 40 x 20 stock box and a bore probe of radius 3.175 at its
/// top centre: in solid stock no wall stands within the ball's search
/// (radius plus its overtravel), so every touch ends in air.
fn stock_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, "PROBE-4", probe_tool(4.0, 30.0)).expect("tool"));
    let b = model::stock_world_aabb(&world).expect("stock box");
    let params = OpParams::Probe {
        clearance_z: Height::of(HeightReference::TopOfStock, 15.0),
        mode: ProbeMode::Bore,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [(b.min.x + b.max.x) * 0.5, (b.min.y + b.max.y) * 0.5, b.max.z],
        radius: 3.175,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: Some(0),
        tolerance: 0.5,
    };
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PROBE-4", SrcRef::Stock, params).expect("create"));
    (world, h)
}

fn generate(world: &World, h: &mut History) -> Vec<Warning> {
    h.execute(world, GenerateOperation::new(world, "Probe1").expect("generate"));
    let e = model::find_by_name(world, "Probe1").expect("op");
    model::toolpath_of(world, &e).expect("cached").warnings
}

#[test]
fn a_bore_probe_in_solid_stock_names_the_touches_that_cannot_reach() {
    let (world, mut h) = stock_world();
    let warns = generate(&world, &mut h);
    let reach: Vec<&Warning> = warns.iter().filter(|w| matches!(w, Warning::ProbeReach { .. })).collect();
    // Solid stock has no bore: every touch's nearest wall is a box
    // face 20 mm out, past the 4.175 mm its search reaches.
    assert_eq!(reach.len(), 4, "every touch misses: {warns:?}");
    for w in reach {
        assert!(w.blocks_post(), "a touch that cannot trip holds the post: {w}");
        assert!(w.to_string().contains("cannot reach"), "{w}");
        assert!(
            matches!(w, Warning::ProbeReach { wall_mm: Some(mm), limit_mm, .. }
                if (*mm - 20.0).abs() < 1e-9 && (*limit_mm - 4.175).abs() < 1e-9),
            "the box faces stand 20 mm out: {w:?}"
        );
    }
    // The post is held: a program whose seeks all end in air never posts.
    let path = std::env::temp_dir().join(format!("camcraft_probe_reach_{}.nc", std::process::id()));
    let err = posting::post_script(&world, &path, TORMACH).expect_err("the post is held");
    assert!(!err.is_empty(), "{err}");
    let _ = std::fs::remove_file(&path);
}

/// One wall quad as two triangles (the ray test is two-sided, so the
/// winding is free).
fn quad(f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// The issue's slot: 6.35 mm wide in Y, 19.05 mm long in X, its centre
/// at the origin, walls from Z 0 to 20. The ray plane is the bore's
/// contact plane, Z 17 (target Z 20, depth 3).
fn slot_facets() -> Vec<Triangle> {
    let (hx, hy) = (9.525, 3.175);
    let mut f = Vec::new();
    // The end walls at X ±9.525: past the 4.175 mm a bore of radius
    // 3.175 can search.
    quad(
        &mut f,
        Point3::new(hx, -hy, 0.0),
        Point3::new(hx, hy, 0.0),
        Point3::new(hx, hy, 20.0),
        Point3::new(hx, -hy, 20.0),
    );
    quad(
        &mut f,
        Point3::new(-hx, -hy, 0.0),
        Point3::new(-hx, hy, 0.0),
        Point3::new(-hx, hy, 20.0),
        Point3::new(-hx, -hy, 20.0),
    );
    // The side walls at Y ±3.175: the Y touches trip them.
    quad(
        &mut f,
        Point3::new(-hx, hy, 0.0),
        Point3::new(hx, hy, 0.0),
        Point3::new(hx, hy, 20.0),
        Point3::new(-hx, hy, 20.0),
    );
    quad(
        &mut f,
        Point3::new(-hx, -hy, 0.0),
        Point3::new(hx, -hy, 0.0),
        Point3::new(hx, -hy, 20.0),
        Point3::new(-hx, -hy, 20.0),
    );
    f
}

fn bore_params(radius: f64) -> ProbeParams {
    ProbeParams {
        mode: ProbeMode::Bore,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: Point3::new(0.0, 0.0, 20.0),
        radius,
        size: [0.0, 0.0],
        ball_diameter: 4.0,
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        clearance_z: 50.0,
    }
}

#[test]
fn the_slots_x_touches_cannot_reach_its_end_walls() {
    let p = bore_params(3.175);
    let path = probe_cycle(&p).expect("the issue's bore cycle");
    let warns = bore_touch_reach(&path, &p, &slot_facets(), 0.0);
    // The two X touches: the end walls stand 9.525 mm out, the search
    // reaches 4.175 (radius 3.175 + overtravel 1.0). The Y touches trip
    // the side walls at 3.175: silent.
    assert_eq!(warns.len(), 2, "the two X touches miss: {warns:?}");
    for w in &warns {
        assert!(w.blocks_post(), "a touch that cannot trip holds the post: {w}");
        assert!(w.to_string().contains("cannot reach"), "{w}");
        assert!(
            matches!(w, Warning::ProbeReach { touch, wall_mm: Some(mm), limit_mm, .. }
                if (*touch == 0 || *touch == 1) && (*mm - 9.525).abs() < 1e-9 && (*limit_mm - 4.175).abs() < 1e-9),
            "the X touches are the ones that miss: {w:?}"
        );
        if let Warning::ProbeReach { at, .. } = *w {
            assert!(at < path.moves.len(), "the finding frames a real move: {at}");
        }
    }
}

#[test]
fn a_bore_whose_walls_stand_at_its_radius_is_clean() {
    // A square bore 6.35 across: every wall stands at 3.175, inside the
    // 4.175 search - every touch trips.
    let h = 3.175;
    let mut f = Vec::new();
    quad(
        &mut f,
        Point3::new(h, -h, 0.0),
        Point3::new(h, h, 0.0),
        Point3::new(h, h, 20.0),
        Point3::new(h, -h, 20.0),
    );
    quad(
        &mut f,
        Point3::new(-h, -h, 0.0),
        Point3::new(-h, h, 0.0),
        Point3::new(-h, h, 20.0),
        Point3::new(-h, -h, 20.0),
    );
    quad(
        &mut f,
        Point3::new(-h, h, 0.0),
        Point3::new(h, h, 0.0),
        Point3::new(h, h, 20.0),
        Point3::new(-h, h, 20.0),
    );
    quad(
        &mut f,
        Point3::new(-h, -h, 0.0),
        Point3::new(h, -h, 0.0),
        Point3::new(h, -h, 20.0),
        Point3::new(-h, -h, 20.0),
    );
    let p = bore_params(h);
    let path = probe_cycle(&p).expect("the clean bore cycle");
    let warns = bore_touch_reach(&path, &p, &f, 0.0);
    assert!(warns.is_empty(), "a wall at the radius trips every touch: {warns:?}");
}

#[test]
fn an_open_end_finds_no_wall_at_all() {
    // The slot with its +X end open: the +X touch finds no surface, the
    // -X touch still misses its wall, the Y touches stay clean.
    let (hx, hy) = (9.525, 3.175);
    let mut f = Vec::new();
    quad(
        &mut f,
        Point3::new(-hx, -hy, 0.0),
        Point3::new(-hx, hy, 0.0),
        Point3::new(-hx, hy, 20.0),
        Point3::new(-hx, -hy, 20.0),
    );
    quad(
        &mut f,
        Point3::new(-hx, hy, 0.0),
        Point3::new(hx, hy, 0.0),
        Point3::new(hx, hy, 20.0),
        Point3::new(-hx, hy, 20.0),
    );
    quad(
        &mut f,
        Point3::new(-hx, -hy, 0.0),
        Point3::new(hx, -hy, 0.0),
        Point3::new(hx, -hy, 20.0),
        Point3::new(-hx, -hy, 20.0),
    );
    let p = bore_params(3.175);
    let path = probe_cycle(&p).expect("the open-end bore cycle");
    let warns = bore_touch_reach(&path, &p, &f, 0.0);
    let mut none = 0;
    let mut far = 0;
    for w in &warns {
        match *w {
            Warning::ProbeReach { wall_mm: None, .. } => none += 1,
            Warning::ProbeReach { wall_mm: Some(mm), .. } if (mm - 9.525).abs() < 1e-9 => far += 1,
            other => panic!("unexpected finding: {other:?}"),
        }
    }
    assert_eq!((none, far), (1, 1), "the open end and the far end: {warns:?}");
}