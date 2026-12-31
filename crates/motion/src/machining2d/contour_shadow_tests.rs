//! Pinning tests for `ShadowIndex`, `IndexedSection`, and `contour_depth` (#6452):
//! exact equivalence against `slice::shadow_above` + `clear_of` (overhangs,
//! straddling facets, vertical walls, sub-micron slivers, populated `large`
//! overflow lists, flat and grid section paths, exact bounds, non-finite
//! inputs), `#3518` unread-section precedence, and bounded work on a
//! multi-thousand-facet filleted overhang mesh.
//!
//! Provenance: synthetic geometric test fixtures only; no external data.

use super::*;
use crate::geometry::slice::{material_above_of, shadow_above};
use super::super::section_index::IndexedSection;

fn tri(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Triangle {
    Triangle {
        a: Point3::new(a[0], a[1], a[2]),
        b: Point3::new(b[0], b[1], b[2]),
        c: Point3::new(c[0], c[1], c[2]),
    }
}

/// Build a closed triangular prism / box `[x0, x1] x [y0, y1] x [z0, z1]` with
/// outward normals.
fn closed_box(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Vec<Triangle> {
    let p = [
        [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
        [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
    ];
    vec![
        tri(p[0], p[3], p[2]), tri(p[0], p[2], p[1]),
        tri(p[4], p[5], p[6]), tri(p[4], p[6], p[7]),
        tri(p[0], p[1], p[5]), tri(p[0], p[5], p[4]),
        tri(p[2], p[3], p[7]), tri(p[2], p[7], p[6]),
        tri(p[3], p[0], p[4]), tri(p[3], p[4], p[7]),
        tri(p[1], p[2], p[6]), tri(p[1], p[6], p[5]),
    ]
}

/// Build a watertight closed solid extruded along X in `[0, 60]` subdivided
/// into `n_u` X-slices, with a stem `y in [0, 40], z in [0, 30]` and a
/// mid-height overhanging shelf protruding to `y = 56` over `z in [12, 22]`
/// (curved underside `y in [40, 56], z in [12, 20]` split into `n_v` steps ->
/// `2 * n_u * n_v` down-facing triangles across `n_v` distinct Z vertex heights).
fn filleted_overhang_mesh(n_u: usize, n_v: usize) -> Vec<Triangle> {
    let mut prof: Vec<(f64, f64)> = Vec::with_capacity(n_v + 7);
    prof.push((0.0, 0.0));
    prof.push((40.0, 0.0));
    for iv in 0..=n_v {
        let t = iv as f64 / n_v as f64;
        let y = 40.0 + 16.0 * t;
        let z = 12.0 + 8.0 * (1.0 - (1.0 - t * t).sqrt());
        prof.push((y, z));
    }
    prof.push((56.0, 22.0));
    prof.push((40.0, 22.0));
    prof.push((40.0, 30.0));
    prof.push((0.0, 30.0));

    let m = prof.len();
    let mut tris = Vec::new();
    for iu in 0..n_u {
        let x0 = 60.0 * (iu as f64 / n_u as f64);
        let x1 = 60.0 * ((iu + 1) as f64 / n_u as f64);
        for j in 0..m {
            let (y0, z0) = prof[j];
            let (y1, z1) = prof[(j + 1) % m];
            // Outward normal for CCW YZ profile extruded along +X: (0, +dx*dz, -dx*dy).
            tris.push(tri([x0, y0, z0], [x0, y1, z1], [x1, y1, z1]));
            tris.push(tri([x0, y0, z0], [x1, y1, z1], [x1, y0, z0]));
        }
    }
    // Watertight end caps via interior star point (20, 18), visible from every profile vertex.
    let (cy, cz) = (20.0, 18.0);
    for j in 0..m {
        let (y0, z0) = prof[j];
        let (y1, z1) = prof[(j + 1) % m];
        tris.push(tri([0.0, cy, cz], [0.0, y1, z1], [0.0, y0, z0]));
        tris.push(tri([60.0, cy, cz], [60.0, y0, z0], [60.0, y1, z1]));
    }
    tris
}

#[test]
fn shadow_index_matches_shadow_above_across_heights_straddles_and_slivers() {
    let heights = [5.0, 11.999999, 12.0, 15.5, 19.0, 22.0, 28.0, 31.0];
    let radii = [0.0, 1.5, 6.0];

    // Pass 1 (grid-only, no spanning triangle in `large`): every veto under or
    // beside the curved shelf must come from the 2D uniform grid cells.
    let base = filleted_overhang_mesh(30, 20);
    let mut grid_idx = ShadowIndex::new(&base);
    assert!(grid_idx.large.is_empty(), "base mesh must route through grid cells, not large");
    let shelf_probes = [
        Point2::new(30.0, 48.0), // directly under curved shelf
        Point2::new(30.0, 58.0), // 2 mm outside shelf
        Point2::new(30.0, 65.0), // 9 mm outside shelf
    ];
    for &z in &heights {
        let ref_region = shadow_above(&base, z).expect("shadow_above base");
        for &r in &radii {
            let need2 = r * r;
            for &p in &shelf_probes {
                let want = super::super::clear_of(&ref_region, &[p], need2);
                let got = grid_idx.clear(&[p], z, r);
                assert_eq!(
                    got, want,
                    "grid mismatch at z={z}, r={r}, p=({}, {}): got={got}, want={want}",
                    p.x, p.y
                );
            }
        }
    }

    // Pass 2 (`large` overflow + sub-nanometer sliver): 30 * 20 * 2 = 1,200+
    // down-facing tris -> grid has > 140 cells so a full-span triangle populates `large`.
    let mut facets = base;
    facets.push(tri([-20.0, -20.0, 28.0], [-20.0, 110.0, 28.0], [110.0, 110.0, 28.0]));
    facets.push(tri([100.0, 100.0, 20.0], [100.0, 110.0, 20.0], [100.0 + 1e-8, 105.0, 20.0]));

    let mut idx = ShadowIndex::new(&facets);
    assert!(!idx.large.is_empty(), "spanning triangle must exercise ShadowIndex.large");

    let probe_pts = [
        Point2::new(30.0, 48.0),   // directly under curved shelf
        Point2::new(30.0, 58.0),   // 2 mm outside shelf
        Point2::new(30.0, 65.0),   // 9 mm outside shelf
        Point2::new(-10.0, 70.0),  // under large spanning triangle only
        Point2::new(-25.0, -25.0), // outside large spanning triangle
        Point2::new(100.0, 105.0), // right on sub-nanometer sliver (must stay clear)
        Point2::new(150.0, 150.0), // far away
    ];

    for &z in &heights {
        let ref_region = shadow_above(&facets, z).expect("shadow_above");
        for &r in &radii {
            let need2 = r * r;
            for &p in &probe_pts {
                let want = super::super::clear_of(&ref_region, &[p], need2);
                let got = idx.clear(&[p], z, r);
                assert_eq!(
                    got, want,
                    "mismatch at z={z}, r={r}, p=({}, {}): got={got}, want={want}",
                    p.x, p.y
                );
            }
        }
    }
}

#[test]
fn shadow_index_fails_closed_on_non_finite_inputs() {
    let facets = closed_box(0.0, 0.0, 0.0, 10.0, 10.0, 10.0);
    let mut idx = ShadowIndex::new(&facets);
    let p = [Point2::new(20.0, 20.0)];
    assert!(!idx.clear(&p, f64::NAN, 1.0));
    assert!(!idx.clear(&p, f64::INFINITY, 1.0));
    assert!(!idx.clear(&p, 5.0, f64::NAN));
    assert!(!idx.clear(&[Point2::new(f64::NAN, 0.0)], 5.0, 1.0));
}

#[test]
fn dense_filleted_overhang_ladder_is_fast_and_stops_at_overhang_floor() {
    // 2,400+ down-facing triangles across 40 distinct vertex Z heights.
    let facets = filleted_overhang_mesh(30, 40);
    // Ring 0: completely outside shelf (y >= 62 vs shelf y <= 56, r = 3) ->
    // must clear ALL 12 heights, exercising every flank height through both
    // IndexedSection and ShadowIndex.
    let clear_ring = vec![
        Point2::new(5.0, 62.0),
        Point2::new(55.0, 62.0),
        Point2::new(55.0, 74.0),
        Point2::new(5.0, 74.0),
        Point2::new(5.0, 62.0),
    ];
    // Ring 1: passes over and under the shelf at y = 48 (outside stem y <= 40,
    // inside shelf y <= 56, z in [12, 22]) -> clears above shelf (z >= 26)
    // and must stop above the shelf top without cutting beneath it.
    let shelf_ring = vec![
        Point2::new(5.0, 48.0),
        Point2::new(55.0, 48.0),
        Point2::new(55.0, 64.0),
        Point2::new(5.0, 64.0),
        Point2::new(5.0, 48.0),
    ];
    let zs: Vec<f64> = (0..12).map(|k| 28.0 - 2.0 * k as f64).collect();
    let mut notes = Vec::new();
    let t0 = std::time::Instant::now();
    let lad = super::super::ladder(&[clear_ring, shelf_ring], &facets, &[], &zs, 30.0, 3.0, 0.0, &mut notes).expect("not cancelled");
    let elapsed = t0.elapsed();

    assert!(lad.unread[0].is_none() && lad.unread[1].is_none(), "readable mesh must not fail closed");
    assert_eq!(
        lad.ring(0).len(),
        zs.len(),
        "ring outside canopy must clear every depth (got {:?})",
        lad.ring(0)
    );
    assert!(
        !lad.ring(1).is_empty(),
        "ring over mid-height shelf must cut levels above the shelf"
    );
    assert!(
        lad.ring(1).iter().all(|&z| z >= 22.0),
        "ring over shelf must stop at or above shelf top Z=22 (got {:?})",
        lad.ring(1)
    );
    assert!(
        lad.ring(1).len() < zs.len(),
        "ring over shelf must stop before lower levels (got {:?})",
        lad.ring(1)
    );
    // Directly confirm that below the shelf (z = 10, y = 48) the section is
    // clear (stem stops at y = 40) and ShadowIndex alone vetoes the overhang.
    let sec_at_10 = material_above_of(&facets, &[], 10.0).expect("section at z=10");
    let under_shelf = [Point2::new(30.0, 48.0)];
    assert!(IndexedSection::new(sec_at_10).clear(&under_shelf, 3.0));
    assert!(!ShadowIndex::new(&facets).clear(&under_shelf, 10.0, 3.0));

    assert!(
        elapsed.as_secs_f64() < 5.0,
        "ShadowIndex depth ladder should finish in < 5 s even in debug (took {:.2} s)",
        elapsed.as_secs_f64()
    );
}

#[test]
fn indexed_section_matches_clear_of_on_dense_holed_region() {
    use crate::geo2d::{Loop, Region};
    let circle = |r: f64, n: usize, cw: bool| -> Loop {
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let a = std::f64::consts::TAU * (i as f64) / (n as f64);
            let a = if cw { -a } else { a };
            pts.push(Point2::new(r * a.cos(), r * a.sin()));
        }
        Loop::new(pts).expect("circle loop")
    };
    // > 720 segments so SegGrid has > 64 cells; a large outer right triangle
    // has a hypotenuse spanning the full grid bbox (> 64 cells -> `SegGrid.large`)
    // while keeping the R=38 hole strictly inside (hypotenuse distance ~70.7).
    let big_tri = Loop::new(vec![
        Point2::new(-100.0, -100.0),
        Point2::new(200.0, -100.0),
        Point2::new(-100.0, 200.0),
    ])
    .expect("outer triangle");
    let region = Region::new(vec![
        big_tri,
        circle(38.0, 400, true),
        circle(22.0, 220, false),
        circle(8.0, 120, true),
    ])
    .expect("dense holed region");
    let indexed = IndexedSection::new(region.clone());
    assert!(indexed.large_len() > 0, "full-span hypotenuse must exercise SegGrid.large");

    for &need in &[0.0, 2.0, 5.0] {
        let need2 = need * need;
        for ix in -11..=11 {
            for iy in -11..=11 {
                let p = Point2::new(ix as f64 * 4.8, iy as f64 * 4.8);
                let want = super::super::clear_of(&region, &[p], need2);
                let got = indexed.clear(&[p], need);
                assert_eq!(got, want, "section mismatch at need={need}, p=({}, {})", p.x, p.y);
            }
        }
    }
    assert!(!indexed.clear(&[Point2::new(f64::NAN, 0.0)], 1.0));
}

#[test]
fn indexed_section_flat_bounds_empty_and_unread_precedence() {
    use crate::geo2d::{Loop, Region};
    // Flat path (<= 64 edges) with horizontal edges and exact gy0 / gy1 probes.
    let rect = Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(10.0, 0.0),
        Point2::new(10.0, 10.0),
        Point2::new(0.0, 10.0),
    ])
    .expect("rect");
    let region = Region::new(vec![rect]).expect("flat region");
    let flat = IndexedSection::new(region.clone());
    let probes = [
        Point2::new(5.0, 0.0),   // exact gy0 horizontal bottom edge
        Point2::new(5.0, 10.0),  // exact gy1 horizontal top edge
        Point2::new(0.0, 5.0),   // exact gx0 left edge
        Point2::new(10.0, 5.0),  // exact gx1 right edge
        Point2::new(5.0, 5.0),   // interior
        Point2::new(12.0, 5.0),  // outside
    ];
    for &need in &[-1.0_f64, 0.0, 1.5] {
        let need2 = need.max(0.0) * need.max(0.0);
        for &p in &probes {
            assert_eq!(flat.clear(&[p], need), super::super::clear_of(&region, &[p], need2));
        }
    }
    assert!(!flat.clear(&[Point2::new(12.0, 5.0)], f64::NAN));
    assert!(!flat.clear(&[Point2::new(12.0, 5.0)], f64::INFINITY));

    // Empty section still fails closed on non-finite inputs.
    let empty = IndexedSection::new(Region::empty());
    assert!(empty.clear(&[Point2::new(0.0, 0.0)], 1.0));
    assert!(!empty.clear(&[Point2::new(f64::NAN, 0.0)], 1.0));
    assert!(!empty.clear(&[Point2::new(0.0, 0.0)], f64::NAN));

    // #3518 precedence: an open mesh fails closed with `unread` even when a
    // down-facing shadow triangle also sits over the ring.
    let open_with_shadow = vec![
        tri([0.0, 0.0, 10.0], [0.0, 20.0, 10.0], [20.0, 20.0, 10.0]), // down-facing overhang
        tri([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0]),    // open wall
    ];
    let ring = vec![
        Point2::new(5.0, 5.0),
        Point2::new(15.0, 5.0),
        Point2::new(15.0, 15.0),
        Point2::new(5.0, 15.0),
        Point2::new(5.0, 5.0),
    ];
    let mut notes = Vec::new();
    let lad = super::super::ladder(&[ring], &open_with_shadow, &[], &[5.0], 10.0, 1.0, 0.0, &mut notes).expect("not cancelled");
    assert!(lad.unread[0].is_some(), "#3518 unread section must still fail closed with shadow present");
}

#[test]
fn shadow_index_treats_hull_boundary_conservatively_at_zero_need() {
    // Down-facing triangle (0,0,10), (0,10,10), (10,0,10): normal (0, 0, -100) < 0.
    // Probe (5, 5) sits on the hypotenuse; at need == 0, closed-boundary check
    // conservatively vetoes it rather than matching half-open Region::contains.
    let facets = vec![tri([0.0, 0.0, 10.0], [0.0, 10.0, 10.0], [10.0, 0.0, 10.0])];
    let mut idx = ShadowIndex::new(&facets);
    assert!(!idx.clear(&[Point2::new(5.0, 5.0)], 5.0, 0.0));
}
