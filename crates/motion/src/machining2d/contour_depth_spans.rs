//! Blocked Z-interval index over a part's facets for the contour depth walk
//! (#8524): at a level plane `z`, returns only the triangles whose Z span can
//! meet any of `material_above`'s probe planes (`z + k * 1e-6`, `k = 1..=3`)
//! including `slice`'s vertex-Z snap margin. A mesh with any non-finite or
//! out-of-range vertex, or an out-of-bounds body range, falls back to the full
//! slice so `material_above_of` emits its exact error.
//!
//! Provenance: textbook sorted-interval block-max stabbing query; no vendor
//! material consulted.

use std::ops::Range;

use crate::geometry::Triangle;

/// Matches `geometry::geo2d::COORD_LIMIT` (`contour_shadow.rs:21`).
const COORD_LIMIT: f64 = 1e12;

/// Number of facets summarized by each `block_max_z` entry.
const BLOCK: usize = 64;
/// Matches `geometry::slice::material_above` (`EPS = 1e-6`, probes `1..=3`).
const PROBE_EPS: f64 = 1e-6;

/// One body's facets sorted by `min_z`, with per-block `max_z` bounds.
struct SpanList {
    items: Vec<(f64, f64, usize)>,
    block_max: Vec<f64>,
}

impl SpanList {
    fn new(facets: &[Triangle], range: Range<usize>) -> Self {
        let mut items: Vec<(f64, f64, usize)> = range
            .map(|idx| {
                let t = &facets[idx];
                let lo = t.a.z.min(t.b.z).min(t.c.z);
                let hi = t.a.z.max(t.b.z).max(t.c.z);
                (lo, hi, idx)
            })
            .collect();
        items.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let block_max: Vec<f64> = items
            .chunks(BLOCK)
            .map(|chunk| chunk.iter().fold(f64::NEG_INFINITY, |acc, &(_, hi, _)| acc.max(hi)))
            .collect();
        SpanList { items, block_max }
    }

    /// The facets that reach the window, in mesh order: the slicer's weld depends on the order.
    fn collect(&self, facets: &[Triangle], win_lo: f64, win_hi: f64, out: &mut Vec<Triangle>) {
        let end = self.items.partition_point(|&(lo, _, _)| lo <= win_hi);
        let mut picked: Vec<usize> = Vec::new();
        for (chunk, &top) in self.items[..end].chunks(BLOCK).zip(&self.block_max) {
            if top >= win_lo {
                picked.extend(chunk.iter().filter(|&&(_, hi, _)| hi >= win_lo).map(|&(_, _, idx)| idx));
            }
        }
        picked.sort_unstable();
        out.extend(picked.into_iter().map(|idx| facets[idx]));
    }
}

/// Spatial index over Z spans of one mesh (single-body or multi-body).
pub(super) struct SpanIndex {
    bodies: Vec<SpanList>,
    multi_body: bool,
    /// True when any vertex fails finite/horizon checks or a body range is
    /// invalid, so callers fall back to the full mesh for exact diagnostics.
    fallback_full: bool,
}

impl SpanIndex {
    pub(super) fn new(facets: &[Triangle], bodies: &[Range<usize>]) -> Self {
        let bad_vertex = facets.iter().any(|t| {
            [t.a, t.b, t.c].iter().any(|p| {
                !p.is_finite()
                    || p.x.abs() >= COORD_LIMIT
                    || p.y.abs() >= COORD_LIMIT
                    || p.z.abs() >= COORD_LIMIT
            })
        });
        let bad_body = bodies.len() >= 2 && bodies.iter().any(|b| b.start > b.end || b.end > facets.len());
        if bad_vertex || bad_body {
            return SpanIndex { bodies: Vec::new(), multi_body: bodies.len() >= 2, fallback_full: true };
        }
        let multi_body = bodies.len() >= 2;
        let lists = if multi_body {
            bodies.iter().map(|b| SpanList::new(facets, b.clone())).collect()
        } else {
            vec![SpanList::new(facets, 0..facets.len())]
        };
        SpanIndex { bodies: lists, multi_body, fallback_full: false }
    }

    /// Return the subset of facets (and matching body ranges) that can meet
    /// any probe of `material_above_of(facets, bodies, z)`, or `None` when the
    /// full mesh must be passed straight through for exact error reporting.
    pub(super) fn reaching(&self, facets: &[Triangle], z: f64) -> Option<(Vec<Triangle>, Vec<Range<usize>>)> {
        if self.fallback_full || !z.is_finite() {
            return None;
        }
        let max_abs_z = z.abs().max((z + 3.0 * PROBE_EPS).abs());
        // Twice `slice_with`'s `z_snap` clamp ensures no boundary rounding drops a crossing facet.
        let z_snap = (max_abs_z * 1e-12).clamp(1e-10, 1e-8) * 2.0;
        let win_lo = z + PROBE_EPS - z_snap;
        let win_hi = z + 3.0 * PROBE_EPS + z_snap;

        let mut out_facets = Vec::new();
        if !self.multi_body {
            if let Some(list) = self.bodies.first() {
                list.collect(facets, win_lo, win_hi, &mut out_facets);
            }
            return Some((out_facets, Vec::new()));
        }
        let mut out_bodies = Vec::with_capacity(self.bodies.len());
        for list in &self.bodies {
            let start = out_facets.len();
            list.collect(facets, win_lo, win_hi, &mut out_facets);
            let end = out_facets.len();
            if start < end {
                out_bodies.push(start..end);
            }
        }
        Some((out_facets, out_bodies))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;
    use crate::geometry::slice::material_above_of;

    fn probe_window(z: f64) -> (f64, f64) {
        let max_abs_z = z.abs().max((z + 3.0 * PROBE_EPS).abs());
        let z_snap = (max_abs_z * 1e-12).clamp(1e-10, 1e-8) * 2.0;
        (z + PROBE_EPS - z_snap, z + 3.0 * PROBE_EPS + z_snap)
    }

    fn scan_reaching(facets: &[Triangle], range: Range<usize>, z: f64) -> Vec<Triangle> {
        let (win_lo, win_hi) = probe_window(z);
        facets[range]
            .iter()
            .copied()
            .filter(|t| {
                let lo = t.a.z.min(t.b.z).min(t.c.z);
                let hi = t.a.z.max(t.b.z).max(t.c.z);
                lo <= win_hi && hi >= win_lo
            })
            .collect()
    }

    fn scan_reaching_bodies(facets: &[Triangle], bodies: &[Range<usize>], z: f64) -> (Vec<Triangle>, Vec<Range<usize>>) {
        if bodies.len() < 2 {
            return (scan_reaching(facets, 0..facets.len(), z), Vec::new());
        }
        let mut out_facets = Vec::new();
        let mut out_bodies = Vec::with_capacity(bodies.len());
        for range in bodies {
            let start = out_facets.len();
            out_facets.extend(scan_reaching(facets, range.clone(), z));
            let end = out_facets.len();
            if start < end {
                out_bodies.push(start..end);
            }
        }
        (out_facets, out_bodies)
    }

    /// Closed cylinder tessellation (> BLOCK facets) with deterministic per-facet corner jitter
    /// that straddles the 1 um exact weld grid while staying inside `WELD_TOL`, shuffled out of
    /// `min_z` order.
    fn jittered_cylinder(cx: f64, cy: f64, r: f64, z_lo: f64, z_hi: f64, seed: u64) -> Vec<Triangle> {
        const SEGS: usize = 12;
        const RINGS: usize = 8;
        let ring_pt = |ring: usize, seg: usize| {
            let angle = std::f64::consts::TAU * (seg % SEGS) as f64 / SEGS as f64;
            let z = z_lo + (z_hi - z_lo) * (ring as f64 / RINGS as f64);
            Point3::new(cx + r * angle.cos(), cy + r * angle.sin(), z)
        };
        let mut tris = Vec::with_capacity(SEGS * (2 * RINGS + 2));
        for ring in 0..RINGS {
            for seg in 0..SEGS {
                let p00 = ring_pt(ring, seg);
                let p10 = ring_pt(ring, seg + 1);
                let p01 = ring_pt(ring + 1, seg);
                let p11 = ring_pt(ring + 1, seg + 1);
                tris.push(Triangle::new(p00, p10, p11));
                tris.push(Triangle::new(p00, p11, p01));
            }
        }
        let bot = Point3::new(cx, cy, z_lo);
        let top = Point3::new(cx, cy, z_hi);
        for seg in 0..SEGS {
            tris.push(Triangle::new(bot, ring_pt(0, seg + 1), ring_pt(0, seg)));
            tris.push(Triangle::new(top, ring_pt(RINGS, seg), ring_pt(RINGS, seg + 1)));
        }

        let mut state = seed;
        let mut next_unit = || {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let frac = ((state >> 11) as f64) / ((1u64 << 53) as f64);
            frac * 2.0 - 1.0
        };
        let mut jitter = |p: Point3| {
            Point3::new(p.x + next_unit() * 0.75e-6, p.y + next_unit() * 0.75e-6, p.z + next_unit() * 3.0e-7)
        };
        for t in &mut tris {
            t.a = jitter(t.a);
            t.b = jitter(t.b);
            t.c = jitter(t.c);
        }
        for i in (1..tris.len()).rev() {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let j = (state as usize) % (i + 1);
            tris.swap(i, j);
        }
        tris
    }

    #[test]
    fn reaching_preserves_mesh_facet_order() {
        let tri = |z0: f64, z1: f64, x: f64| {
            Triangle::new(Point3::new(x, 0.0, z0), Point3::new(x + 1.0, 0.0, z1), Point3::new(x, 1.0, z0))
        };
        // Intentionally unsorted by min_z across >1 block (BLOCK = 64).
        let facets: Vec<Triangle> = (0..140)
            .map(|i| {
                let z = 10.0 - (i as f64) * 0.05;
                tri(z - 4.0, z + 4.0, i as f64)
            })
            .collect();
        let idx = SpanIndex::new(&facets, &[]);
        let (got, got_bodies) = idx.reaching(&facets, 5.0).expect("filtered");
        let expected = scan_reaching(&facets, 0..facets.len(), 5.0);
        assert!(!expected.is_empty() && expected.len() < facets.len(), "expected strict subset");
        assert!(got_bodies.is_empty());
        assert_eq!(got, expected, "filtered facets must match full scan in exact mesh order");
    }

    #[test]
    fn filtered_material_above_matches_unfiltered_on_closed_jittered_mesh() {
        let facets = jittered_cylinder(0.0, 0.0, 5.0, 0.0, 12.0, 0x8582_8730);
        let idx = SpanIndex::new(&facets, &[]);
        let mut ok_non_empty = 0usize;
        let mut filtered_smaller = 0usize;

        for z in [-1.0, 0.5, 2.25, 4.75, 6.1, 8.3, 10.8, 13.0] {
            let (got_facets, got_bodies) = idx.reaching(&facets, z).expect("filtered");
            let (exp_facets, exp_bodies) = scan_reaching_bodies(&facets, &[], z);
            assert_eq!(got_facets, exp_facets, "z = {z}: facet scan mismatch");
            assert_eq!(got_bodies, exp_bodies, "z = {z}: body range mismatch");
            if got_facets.len() < facets.len() {
                filtered_smaller += 1;
            }
            let filtered = material_above_of(&got_facets, &got_bodies, z);
            let unfiltered = material_above_of(&facets, &[], z);
            assert_eq!(filtered, unfiltered, "z = {z}: filtered and unfiltered material_above_of differ");
            if let Ok(ref region) = unfiltered
                && !region.is_empty()
            {
                ok_non_empty += 1;
            }
        }
        assert!(ok_non_empty >= 5, "expected non-empty sections across interior planes, got {ok_non_empty}");
        assert!(filtered_smaller >= 5, "expected span index to drop non-reaching facets");
    }

    #[test]
    fn filtered_material_above_matches_unfiltered_on_two_bodies() {
        let mut facets = jittered_cylinder(0.0, 0.0, 4.0, 0.0, 12.0, 0x1111_8730);
        let split = facets.len();
        facets.extend(jittered_cylinder(15.0, 0.0, 4.0, 6.0, 18.0, 0x2222_8730));
        let bodies = [0..split, split..facets.len()];
        let idx = SpanIndex::new(&facets, &bodies);

        let mut saw_one_body = false;
        let mut saw_two_bodies = false;
        let mut saw_empty = false;

        for z in [2.25, 4.5, 7.25, 9.75, 14.25, 16.5, 20.0] {
            let (got_facets, got_bodies) = idx.reaching(&facets, z).expect("filtered");
            let (exp_facets, exp_bodies) = scan_reaching_bodies(&facets, &bodies, z);
            assert_eq!(got_facets, exp_facets, "z = {z}: facet scan mismatch");
            assert_eq!(got_bodies, exp_bodies, "z = {z}: body range mismatch");

            match got_bodies.len() {
                0 => saw_empty = true,
                1 => saw_one_body = true,
                2 => saw_two_bodies = true,
                n => panic!("unexpected body count {n} at z = {z}"),
            }

            let filtered = material_above_of(&got_facets, &got_bodies, z);
            let unfiltered = material_above_of(&facets, &bodies, z);
            assert_eq!(filtered, unfiltered, "z = {z}: filtered and unfiltered material_above_of differ");
            if !got_bodies.is_empty() {
                assert!(
                    !unfiltered.expect("valid closed bodies").is_empty(),
                    "z = {z}: expected non-empty section"
                );
            }
        }
        assert!(saw_one_body, "expected planes cutting one body");
        assert!(saw_two_bodies, "expected planes cutting both bodies");
        assert!(saw_empty, "expected plane cutting neither body");
    }

    /// #8933: the window limits of `reaching`, from literals (not from the
    /// production formula). At level 5.0 the probe planes are 5.000001,
    /// 5.000002 and 5.000003, and the vertex-snap margin is 2e-10 on each side,
    /// so the window is [5.0000009998, 5.0000030002]. "Just beyond" is 3e-10
    /// past a probe plane (1e-10 outside the margin); "in the margin" is 1e-10.
    /// Each facet is its own one-facet mesh, so its block gate sees only it.
    #[test]
    fn reaching_window_limits_at_probe_planes() {
        let z = 5.0;
        // (lowest vertex Z, highest vertex Z, kept, what the row holds)
        let rows: [(f64, f64, bool, &str); 11] = [
            (4.0, 5.000001, true, "top on probe plane 1"),
            (4.0, 5.000002, true, "top on probe plane 2"),
            (4.0, 5.000001 - 1e-10, true, "top in the snap margin below plane 1"),
            (4.0, 5.000001 - 3e-10, false, "top just beyond the window below plane 1"),
            (5.000003, 6.0, true, "bottom on probe plane 3"),
            (5.000002, 6.0, true, "bottom on probe plane 2"),
            (5.000003 + 1e-10, 6.0, true, "bottom in the snap margin above plane 3"),
            (5.000003 + 3e-10, 6.0, false, "bottom just beyond the window above plane 3"),
            (5.0000015, 5.0000025, true, "whole span between planes 1 and 3"),
            (5.000002, 5.000002, true, "flat facet on probe plane 2"),
            (4.0, 6.0, true, "span across all three planes"),
        ];
        let mut wrong = Vec::new();
        for &(lo, hi, want, what) in &rows {
            let facet = Triangle::new(Point3::new(0.0, 0.0, lo), Point3::new(1.0, 0.0, hi), Point3::new(0.0, 1.0, lo));
            let facets = [facet];
            let idx = SpanIndex::new(&facets, &[]);
            let (got, bodies) = idx.reaching(&facets, z).expect("finite mesh and level are filtered");
            assert!(bodies.is_empty(), "single-body mesh returns no body ranges");
            if (got.len() == 1) != want {
                wrong.push(format!("{what} [{lo}, {hi}]: kept {}, want {want}", got.len() == 1));
            }
        }
        assert!(wrong.is_empty(), "window limits moved:\n{}", wrong.join("\n"));
    }
}
