//! #3035: a cancel point inside the generators. With this thread's cancel
//! flag set (`camcraft_motion::cancel::Scope`), the waterline rings and the
//! 3D Pocket ladder stop at their next Z level with `GenError::Cancelled`
//! and emit no path. Without a scope, or with the flag clear, they cut as
//! before. The raster family (Parallel, ParallelMulti, Scallop, Swarf)
//! stops at its next line, the Morph loft at its next level, and the
//! Pencil and Corner passes at their next edge or run.
//!
//! Provenance: our own tests over our own generators; analytic box fixtures.
//!
//! Gate map: covers camcraft_motion::cancel, camcraft_motion::finishing3d, camcraft_motion::machining3d.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use camcraft_motion::cancel::{inner_points_reached, points_reached, Scope};
use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::finishing3d::{
    contour, corner, deburr, flat, flow, geodesic, morph, morphed_spiral, parallel, pencil,
    project, radial, spiral, swarf, swarf_multi, waterline, DeburrBreak, DeburrParams,
    Finish3DParams, FinishPattern, GapLink, UnreachableEdges,
};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{pocket3d, Pocket3DParams};
use camcraft_motion::multiaxis::{contour5d, AxisControl};

/// A solid axis-aligned box as six quads, outward CCW.
fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let mut t = Vec::with_capacity(12);
    for (a, b, c, d) in [(4, 5, 7, 6), (0, 2, 3, 1), (0, 1, 5, 4), (2, 6, 7, 3), (1, 3, 7, 5), (2, 0, 4, 6)] {
        t.push(Triangle::new(v(a), v(b), v(c)));
        t.push(Triangle::new(v(a), v(c), v(d)));
    }
    t
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 6.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 9.0,
        bottom_z: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

fn pocket() -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 8.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -10.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
    }
}

fn flag(set: bool) -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(set))
}

#[test]
fn a_cancelled_waterline_stops_with_no_path() {
    let part = box_facets([-10.0, -10.0, 0.0], [10.0, 10.0, 10.0]);
    assert!(waterline(&part, &finish()).is_ok(), "the fixture cuts without a scope");
    let _scope = Scope::install(flag(true));
    assert_eq!(waterline(&part, &finish()), Err(GenError::Cancelled));
}

#[test]
fn a_cancelled_3d_pocket_stops_with_no_path() {
    let slab = box_facets([-20.0, -20.0, -20.0], [20.0, 20.0, -10.0]);
    let region = camcraft_motion::geometry::slice::project(&slab, 64).expect("footprint");
    {
        let _clear = Scope::install(flag(false));
        assert!(pocket3d(&slab, &region, &pocket()).is_ok(), "a clear flag cuts as before");
    }
    let _scope = Scope::install(flag(true));
    assert_eq!(pocket3d(&slab, &region, &pocket()), Err(GenError::Cancelled));
}

// The finishing generators below (#3035, second part). The raster tests
// run with the waterline rings off, so only the raster's own cancel point
// can stop them: the rings' point is not reached.

fn block() -> Vec<Triangle> {
    box_facets([-10.0, -10.0, 0.0], [10.0, 10.0, 10.0])
}

/// The raster family on the block's top face, with no ring pass.
fn raster(pattern: FinishPattern) -> Finish3DParams {
    Finish3DParams { pattern, waterlines: false, top_z: 10.0, bottom_z: 0.0, ..finish() }
}

/// A floor (z = 0) and a wall (y = 0) that meet in a 90 degree concave
/// corner along x.
fn crease() -> Vec<Triangle> {
    let p = Point3::new;
    let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut f = quad([p(0.0, 0.0, 0.0), p(40.0, 0.0, 0.0), p(40.0, 20.0, 0.0), p(0.0, 20.0, 0.0)]).to_vec();
    f.extend(quad([p(0.0, 0.0, 0.0), p(0.0, 0.0, 20.0), p(40.0, 0.0, 20.0), p(40.0, 0.0, 0.0)]));
    f
}

fn corner_params(pattern: FinishPattern) -> Finish3DParams {
    Finish3DParams { pattern, tool_diameter: 10.0, top_z: 20.0, bottom_z: 0.0, ..finish() }
}

/// The cancel points that `run` reaches on this thread.
fn points(run: impl FnOnce()) -> u64 {
    let n0 = points_reached();
    run();
    points_reached().wrapping_sub(n0)
}

/// `run` cuts without a scope and with a clear flag, and stops with
/// `Cancelled` when the flag is set.
fn stops_only_when_cancelled(label: &str, run: impl Fn() -> Result<Toolpath, GenError>) {
    assert!(run().is_ok(), "{label}: the fixture cuts without a scope: {:?}", run());
    {
        let _clear = Scope::install(flag(false));
        assert!(run().is_ok(), "{label}: a clear flag cuts as before");
    }
    let _scope = Scope::install(flag(true));
    assert_eq!(run(), Err(GenError::Cancelled), "{label}");
}

#[test]
fn a_cancelled_parallel_stops_with_no_path() {
    stops_only_when_cancelled("parallel", || parallel(&block(), &raster(FinishPattern::Parallel)));
}

#[test]
fn a_cancelled_scallop_stops_with_no_path() {
    stops_only_when_cancelled("scallop", || parallel(&block(), &raster(FinishPattern::Scallop)));
    stops_only_when_cancelled("parallel_multi", || parallel(&block(), &raster(FinishPattern::ParallelMulti)));
}

#[test]
fn a_cancelled_swarf_stops_with_no_path() {
    stops_only_when_cancelled("swarf", || swarf(&block(), &raster(FinishPattern::Parallel), 1.0, 0.0));
    stops_only_when_cancelled("swarf_multi", || swarf_multi(&block(), &raster(FinishPattern::Parallel), 1.0, 0.0, 2));
}

#[test]
fn a_cancelled_pencil_stops_with_no_path() {
    stops_only_when_cancelled("pencil", || pencil(&crease(), &corner_params(FinishPattern::Pencil)));
    stops_only_when_cancelled("corner", || corner(&crease(), &corner_params(FinishPattern::Corner)));
}

#[test]
fn a_cancelled_morph_stops_with_no_path() {
    let p = Finish3DParams { pattern: FinishPattern::Morph, ..finish() };
    stops_only_when_cancelled("morph", || morph(&block(), &p));
    // The rings run first and have a cancel point of their own, so a set
    // flag does not show the loft's point. The count does: the loft loop
    // reaches one point for each level, on top of the rings' one.
    let rings = points(|| assert!(waterline(&block(), &p).is_ok()));
    let lofted = points(|| assert!(morph(&block(), &p).is_ok()));
    assert!(rings > 0, "the ring ladder has levels");
    assert_eq!(lofted, 2 * rings, "the loft loop has a cancel point at each level");
}

#[test]
fn the_pencil_has_a_cancel_point_at_each_edge_and_each_run() {
    // The crease has nine edges (each quad has four sides and a diagonal,
    // and the two quads share one side) and one corner run.
    let n = points(|| assert!(corner(&crease(), &corner_params(FinishPattern::Corner)).is_ok()));
    assert_eq!(n, 9 + 1, "one cancel point for each edge and one for each run");
}

#[test]
fn a_cancelled_flow_polar_shadow_flat_geodesic_deburr_and_contour5d_stop_with_no_path() {
    let f = block();
    let dir = |_: camcraft_motion::geo2d::Point2| (1.0, 0.0);
    stops_only_when_cancelled("flow", || flow(&f, &raster(FinishPattern::Parallel), &dir));
    stops_only_when_cancelled("radial", || radial(&f, &raster(FinishPattern::Radial)));
    stops_only_when_cancelled("spiral", || spiral(&f, &raster(FinishPattern::Spiral)));
    stops_only_when_cancelled("morphed_spiral", || morphed_spiral(&f, &raster(FinishPattern::MorphSpiral)));
    stops_only_when_cancelled("contour", || contour(&f, &raster(FinishPattern::Contour)));
    stops_only_when_cancelled("project", || project(&f, &raster(FinishPattern::Project)));
    stops_only_when_cancelled("flat", || flat(&f, &raster(FinishPattern::Flat)));
    let mut open_sheet = Vec::new();
    for j in 0..6 {
        for i in 0..6 {
            let (x0, y0) = (i as f64 * 4.0, j as f64 * 4.0);
            let p00 = Point3::new(x0, y0, 0.0);
            let p10 = Point3::new(x0 + 4.0, y0, 0.0);
            let p11 = Point3::new(x0 + 4.0, y0 + 4.0, 0.0);
            let p01 = Point3::new(x0, y0 + 4.0, 0.0);
            open_sheet.push(Triangle::new(p00, p10, p11));
            open_sheet.push(Triangle::new(p00, p11, p01));
        }
    }
    let geo_p = Finish3DParams {
        pattern: FinishPattern::Geodesic,
        tool_diameter: 6.0,
        top_z: 20.0,
        bottom_z: -5.0,
        waterlines: false,
        ..finish()
    };
    stops_only_when_cancelled("geodesic", || geodesic(&open_sheet, &geo_p));
    let db_p = DeburrParams {
        width: 1.0,
        tip_angle_deg: 90.0,
        clearance_z: 20.0,
        top_z: 20.0,
        bottom_z: 0.0,
        feed: 500.0,
        plunge_feed: 100.0,
        min_edge_angle_deg: 0.0,
        exclude_holes: false,
        hole_min_diameter: 0.0,
        hole_max_diameter: 0.0,
        unreachable: UnreachableEdges::SkipWithNote,
        sizing: DeburrBreak::default(),
    };
    stops_only_when_cancelled("deburr", || deburr(&f, &db_p));
    let stamped_only = points(|| {
        assert!(contour5d(&f, &finish(), &AxisControl::default(), None).is_ok());
    });
    let base_only = points(|| {
        assert!(waterline(&f, &finish()).is_ok());
    });
    assert!(
        stamped_only > base_only,
        "stamp_axes must add a cancel point on top of waterline ({stamped_only} <= {base_only})"
    );
}

#[test]
fn a_single_adaptive_level_has_inner_cancel_points() {
    let slab = box_facets([-20.0, -20.0, -20.0], [20.0, 20.0, -10.0]);
    let region = camcraft_motion::geometry::slice::project(&slab, 64).expect("footprint");
    let p = Pocket3DParams {
        strategy: PocketStrategy::Adaptive,
        bottom_z: -5.0,
        stepdown: 10.0,
        ..pocket()
    };
    let n0 = inner_points_reached();
    assert!(pocket3d(&slab, &region, &p).is_ok());
    let inner = inner_points_reached().wrapping_sub(n0);
    assert!(inner > 1, "expected inner adaptive cancel points inside the single level, got {inner}");
}

#[test]
fn a_mould_core_waterline_and_dexel_above_emit_clean_non_empty_output() {
    // Synthetic mould core: 80x60x10 base + 32x64 half-ellipsoid boss (4096 boss tris).
    let mut core = box_facets([-40.0, -30.0, 0.0], [40.0, 30.0, 10.0]);
    let (n_lat, n_lon) = (32usize, 64usize);
    let (rx, ry, rz) = (25.0, 18.0, 18.0);
    let pt = |k: usize, j: usize| -> Point3 {
        let ph = (std::f64::consts::FRAC_PI_2) * k as f64 / n_lat as f64;
        let th = std::f64::consts::TAU * j as f64 / n_lon as f64;
        Point3::new(rx * ph.sin() * th.cos(), ry * ph.sin() * th.sin(), 10.0 + rz * ph.cos())
    };
    let apex = Point3::new(0.0, 0.0, 10.0 + rz);
    for j in 0..n_lon {
        let j2 = (j + 1) % n_lon;
        core.push(Triangle::new(apex, pt(1, j), pt(1, j2)));
    }
    for k in 1..n_lat {
        for j in 0..n_lon {
            let j2 = (j + 1) % n_lon;
            core.push(Triangle::new(pt(k, j), pt(k + 1, j), pt(k + 1, j2)));
            core.push(Triangle::new(pt(k, j), pt(k + 1, j2), pt(k, j2)));
        }
    }
    let p = Finish3DParams {
        tool_diameter: 6.0,
        tolerance: 0.05,
        clearance_z: 35.0,
        top_z: 28.0,
        bottom_z: 10.0,
        ..finish()
    };
    let path = waterline(&core, &p).expect("mould core waterline");
    assert!(!path.moves.is_empty());

    // Dexel::above across a cut strip grid must keep exact uncovered cell area.
    let mut dex = camcraft_motion::stock_sim::Dexel::block(-40.0, -30.0, 40.0, 30.0, 30.0, 0.25).expect("dexel");
    let m = camcraft_motion::cl::Move {
        kind: camcraft_motion::cl::MoveKind::Feed,
        from: Point3::new(-35.0, -25.0, 15.0),
        to: Point3::new(35.0, 25.0, 15.0),
        arc: None,
        feed: Some(500.0),
        axis: None,
        rotary: None,
    };
    dex.subtract(&m, 6.0, 0.01);
    let reg = dex.above(20.0).expect("dexel above");
    assert!(!reg.is_empty());
    assert!(reg.area() < 80.0 * 60.0 && reg.area() > 0.5 * 80.0 * 60.0);
}
