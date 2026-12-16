//! #6306: closed-ring entry search tests every vertex when the start
//! vertex's plunge column is blocked, instead of sampling every
//! `n / 256`-th vertex.
//! Fixture: a vertical cylinder under an overhead canopy with one narrow
//! clear-column opening centered on a non-sampled vertex.

use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::{Point3, Triangle};

use super::params::{Finish3DParams, FinishPattern, GapLink, dirs};
use super::rings::emit_rings_with_trim;
use super::scan::{facet_polygon, level_region};
use super::support::{build_sups, column_clear};

const R: f64 = 3.0;
const CYL_R: f64 = 10.0;
const TOL: f64 = 0.0001;
const Z_TIP: f64 = 5.0;
const CLEAR_Z: f64 = 20.0;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A vertical 32-gon cylinder of radius `CYL_R` from `z = 0` to `z = 10`.
fn cylinder() -> Vec<Triangle> {
    let n = 32usize;
    let mut f = Vec::new();
    let bot = p3(0.0, 0.0, 0.0);
    let top = p3(0.0, 0.0, 10.0);
    for i in 0..n {
        let a0 = std::f64::consts::TAU * i as f64 / n as f64;
        let a1 = std::f64::consts::TAU * ((i + 1) % n) as f64 / n as f64;
        let (x0, y0) = (CYL_R * a0.cos(), CYL_R * a0.sin());
        let (x1, y1) = (CYL_R * a1.cos(), CYL_R * a1.sin());
        let (b0, b1) = (p3(x0, y0, 0.0), p3(x1, y1, 0.0));
        let (t0, t1) = (p3(x0, y0, 10.0), p3(x1, y1, 10.0));
        f.push(Triangle::new(b0, b1, t1));
        f.push(Triangle::new(b0, t1, t0));
        f.push(Triangle::new(top, t0, t1));
        f.push(Triangle::new(bot, b1, b0));
    }
    f
}

/// A closed axis-aligned box from `(x0, y0, z0)` to `(x1, y1, z1)`.
fn box_tris(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Vec<Triangle> {
    let c = [
        p3(x0, y0, z0),
        p3(x1, y0, z0),
        p3(x1, y1, z0),
        p3(x0, y1, z0),
        p3(x0, y0, z1),
        p3(x1, y0, z1),
        p3(x1, y1, z1),
        p3(x0, y1, z1),
    ];
    [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ]
    .into_iter()
    .map(|[a, b, d]| Triangle::new(c[a], c[b], c[d]))
    .collect()
}

fn params() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: TOL,
        chord_tolerance: None,
        clearance_z: CLEAR_Z,
        retract_z: None,
        top_z: Z_TIP,
        bottom_z: Z_TIP,
        feed: 800.0,
        plunge_feed: 200.0,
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

#[test]
fn closed_ring_entry_search_finds_clear_vertex_between_old_stride_samples() {
    let p = params();
    let cyl = cylinder();
    let ds = dirs(R, p.tolerance);
    let region = level_region(&cyl, R, Z_TIP + R, &ds).expect("level region");
    let ccw: Vec<_> = region.loops().iter().filter(|l| l.is_ccw()).collect();
    assert_eq!(ccw.len(), 1, "expected one outer cylinder loop");
    let pts = ccw[0].points();
    let n = pts.len();
    assert!(
        n > 511,
        "ring must have >511 vertices for stride >= 2, got {n}"
    );
    let stride = (n / 256).max(1);
    assert!(stride >= 3, "expected stride >= 3, got {stride} for n={n}");

    // Pick a non-sampled vertex whose Chebyshev distance to every old stride
    // sample (0, stride, 2*stride, ...) is maximal, then place an overhead
    // canopy (z = 12..15 > cz + R = 11) with one square opening centered there.
    let cheb =
        |a: crate::geo2d::Point2, b: crate::geo2d::Point2| (a.x - b.x).abs().max((a.y - b.y).abs());
    let (target_idx, min_sample_dist) = (1..n)
        .filter(|&k| k % stride != 0)
        .map(|k| {
            let d = (0..n)
                .step_by(stride)
                .map(|i| cheb(pts[i], pts[k]))
                .fold(f64::INFINITY, f64::min);
            (k, d)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("at least one non-sampled vertex");
    assert!(
        min_sample_dist > 0.01,
        "expected separated vertex, got {min_sample_dist}"
    );

    let target = pts[target_idx];
    let half_open = (R - TOL) + min_sample_dist * 0.5;
    let (ox0, ox1) = (target.x - half_open, target.x + half_open);
    let (oy0, oy1) = (target.y - half_open, target.y + half_open);

    let mut facets = cyl;
    facets.extend(box_tris(-25.0, -25.0, 12.0, ox0, 25.0, 15.0));
    facets.extend(box_tris(ox1, -25.0, 12.0, 25.0, 25.0, 15.0));
    facets.extend(box_tris(ox0, -25.0, 12.0, ox1, oy0, 15.0));
    facets.extend(box_tris(ox0, oy1, 12.0, ox1, 25.0, 15.0));

    let sups = build_sups(&facets, R);
    let clear_at =
        |q: crate::geo2d::Point2| column_clear(q.x, q.y, Z_TIP + R, CLEAR_Z + R, R - TOL, &sups);
    assert!(
        clear_at(target),
        "target vertex pts[{target_idx}] must have a clear plunge column"
    );
    assert!(!clear_at(pts[0]), "start vertex pts[0] must be blocked");
    for i in (stride..n).step_by(stride) {
        assert!(
            !clear_at(pts[i]),
            "old stride sample pts[{i}]={:?} must be blocked (n={n}, stride={stride}, target_idx={target_idx}, target={target:?}, min_d={min_sample_dist}, box=({ox0}..{ox1}, {oy0}..{oy1}))",
            pts[i]
        );
    }

    let mut b = PathBuilder::approached(p3(0.0, 0.0, CLEAR_Z));
    let mut last = None;
    let emitted = emit_rings_with_trim(&mut b, &p, &facets, &[Z_TIP], &ds, &mut last, false)
        .expect("emit rings");
    let path = b.finish();

    assert!(
        emitted,
        "ring with clear vertex pts[{target_idx}] must be cut, not refused"
    );
    assert!(
        !path.notes.iter().any(|note| note.contains("refused")),
        "no ring entry may be refused: {:?}",
        path.notes
    );
    assert!(
        path.moves
            .iter()
            .any(|m| m.kind == MoveKind::Feed && (m.to.z - Z_TIP).abs() < 1e-9),
        "expected feed moves on the closed ring at Z_TIP"
    );
}

#[test]
fn shallow_edge_supports_do_not_leak_endpoints_and_preserve_mirror_symmetry() {
    // Groove-wall facet from wrapped.obj at cz = 3.7429503456318045, r = 3.0,
    // whose shallow edge had |t| = ~2e-15 at k = steps on libm sin(asin(...)),
    // flipping hull topology across platforms (#4604).
    const CZ: f64 = 3.7429503456318045;
    let ds = dirs(R, 0.2);
    let tri_pos = Triangle::new(
        p3(1.0, 8.47035169, 1.49355154),
        p3(1.0, 8.08231551, 2.94172227),
        p3(2.0, 8.37963782, 3.04993874),
    );
    let tri_neg = Triangle::new(
        p3(-1.0, 8.47035169, 1.49355154),
        p3(-2.0, 8.37963782, 3.04993874),
        p3(-1.0, 8.08231551, 2.94172227),
    );
    let hull_pos = facet_polygon(&tri_pos, R, CZ, &ds);
    let hull_neg = facet_polygon(&tri_neg, R, CZ, &ds);
    assert_eq!(hull_pos.len(), hull_neg.len());
    // Endpoint tangency leak produced ~(0.096757, 10.828619) near x = 0.097.
    assert!(
        hull_pos.iter().all(|p| !((p.x - 0.096757).abs() < 1e-3 && (p.y - 10.828619).abs() < 1e-3)),
        "endpoint t=0/1 must not leak into shallow-edge samples: {hull_pos:?}"
    );
    for p in &hull_pos {
        assert!(
            hull_neg.iter().any(|q| (q.x + p.x).abs() < 1e-9 && (q.y - p.y).abs() < 1e-9),
            "mirrored facet must produce mirrored hull vertex for {p:?} in {hull_neg:?}"
        );
    }

    // Interior shallow-edge samples (steps >= 2) must also stay mirror-symmetric.
    let steep_pos = Triangle::new(
        p3(2.0, 8.91742431, 0.0),
        p3(3.0, 8.9270799, 3.24919136),
        p3(3.0, 9.5, 0.0),
    );
    let steep_neg = Triangle::new(
        p3(-2.0, 8.91742431, 0.0),
        p3(-3.0, 9.5, 0.0),
        p3(-3.0, 8.9270799, 3.24919136),
    );
    let sp = facet_polygon(&steep_pos, R, CZ, &ds);
    let sn = facet_polygon(&steep_neg, R, CZ, &ds);
    assert_eq!(sp.len(), sn.len());
    for p in &sp {
        assert!(
            sn.iter().any(|q| (q.x + p.x).abs() < 1e-9 && (q.y - p.y).abs() < 1e-9),
            "interior shallow samples must be symmetric for {p:?} in {sn:?}"
        );
    }
}
