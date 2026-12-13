//! Direct point-to-triangle overhead shadow clearance for the 2D contour depth
//! ladder (#6452).
//!
//! For convex polygons `P_j` with union `U = union_j P_j` and clearance `r > 0`,
//! `p` lies outside `U` with `dist(p, dU) >= r` iff `p` lies outside every `P_j`
//! with `dist(p, dP_j) >= r` (at `r == 0`, each clipped hull is treated as closed
//! so hull-boundary points are conservatively vetoed). Building one 2D uniform-grid
//! index over the part's down-facing triangles (`n.z < 0`) avoids re-running
//! `slice::shadow_above` (`Region::union_all` / Clipper2) at every flank-probe Z
//! height; it agrees with `slice::shadow_above` except within about 1 um of `need`
//! (inside `LEGAL_SLACK`), and keeps sub-grid sliver tips the Clipper2 union drops.
//!
//! Provenance: textbook uniform 2D grid broad-phase, Sutherland-Hodgman
//! half-space clipping, Andrew's monotone chain on the 1 nm integer grid, and
//! convex-polygon point/segment distance; no vendor material consulted.

use crate::geo2d::{Point2, SCALE};
use crate::geometry::{Point3, Triangle};

const SHADOW_EPS: f64 = 1e-6;
const COORD_LIMIT: f64 = 1e12;
const MAX_GRID_DIM: usize = 128;
const LARGE_CELL_SPAN: usize = 64;

#[derive(Clone, Copy)]
struct DownTri {
    v: [Point3; 3],
    min_z: f64,
    max_z: f64,
    bounds: [f64; 4], // [min_x, min_y, max_x, max_y] padded by SHADOW_EPS
    full_hull: Option<[Point2; 3]>,
}

/// Spatial index over down-facing triangles for overhead shadow clearance tests.
pub(super) struct ShadowIndex {
    tris: Vec<DownTri>,
    global_max_z: f64,
    unread_above: f64,
    gx0: f64,
    gy0: f64,
    gx1: f64,
    gy1: f64,
    inv_dx: f64,
    inv_dy: f64,
    nx: usize,
    ny: usize,
    cell_offsets: Vec<usize>,
    cell_tris: Vec<usize>,
    cell_max_z: Vec<f64>,
    large: Vec<usize>,
    seen: Vec<u32>,
    stamp: u32,
}

fn quantize(v: f64) -> Option<i64> {
    (v.is_finite() && v.abs() < COORD_LIMIT).then(|| (v * SCALE).round() as i64)
}

fn turn_i128(o: (i64, i64), a: (i64, i64), b: (i64, i64)) -> i128 {
    let (ax, ay) = (i128::from(a.0) - i128::from(o.0), i128::from(a.1) - i128::from(o.1));
    let (bx, by) = (i128::from(b.0) - i128::from(o.0), i128::from(b.1) - i128::from(o.1));
    ax * by - ay * bx
}

fn chain_4(pts: impl Iterator<Item = (i64, i64)>) -> ([(i64, i64); 4], usize) {
    let mut out = [(0i64, 0i64); 4];
    let mut n = 0usize;
    for p in pts {
        while n >= 2 && turn_i128(out[n - 2], out[n - 1], p) <= 0 {
            n -= 1;
        }
        out[n] = p;
        n += 1;
    }
    (out, n)
}

/// Stack-allocated quantized CCW convex hull for up to 4 points, matching
/// `geo2d::Loop::convex_hull` (1 nm grid snap, collinear/zero-area drop).
fn quantized_hull_4(pts: &[Point2], n: usize) -> ([Point2; 4], usize) {
    let mut g = [(0i64, 0i64); 4];
    for (i, &p) in pts[..n].iter().enumerate() {
        let (Some(qx), Some(qy)) = (quantize(p.x), quantize(p.y)) else {
            return ([Point2::new(0.0, 0.0); 4], 0);
        };
        g[i] = (qx, qy);
    }
    g[..n].sort_unstable();
    let mut un = 0usize;
    for i in 0..n {
        if un == 0 || g[i] != g[un - 1] {
            g[un] = g[i];
            un += 1;
        }
    }
    if un < 3 {
        return ([Point2::new(0.0, 0.0); 4], 0);
    }
    let (lower, ln) = chain_4(g[..un].iter().copied());
    let (upper, un2) = chain_4(g[..un].iter().rev().copied());
    let mut out = [Point2::new(0.0, 0.0); 4];
    let mut on = 0usize;
    for &(x, y) in lower[..ln.saturating_sub(1)].iter().chain(&upper[..un2.saturating_sub(1)]) {
        if on < 4 {
            out[on] = Point2::new(x as f64 / SCALE, y as f64 / SCALE);
            on += 1;
        }
    }
    (out, if on < 3 { 0 } else { on })
}

/// Stack-allocated Sutherland-Hodgman clip of triangle `v` against `z >= c`,
/// matching `slice::clip_above`.
fn clip_above_xy(v: [Point3; 3], c: f64) -> ([Point2; 4], usize) {
    let mut out = [Point2::new(0.0, 0.0); 4];
    let mut n = 0usize;
    for i in 0..3 {
        let (p, q) = (v[i], v[(i + 1) % 3]);
        let (pin, qin) = (p.z >= c, q.z >= c);
        if pin && n < 4 {
            out[n] = Point2::new(p.x, p.y);
            n += 1;
        }
        if pin != qin && n < 4 {
            let t = (c - p.z) / (q.z - p.z);
            out[n] = Point2::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t);
            n += 1;
        }
    }
    (out, n)
}

fn point_clear_of_convex(p: Point2, poly: &[Point2], need2: f64) -> bool {
    let len = poly.len();
    let mut inside = true;
    for k in 0..len {
        let (a, b) = (poly[k], poly[(k + 1) % len]);
        if (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) < 0.0 {
            inside = false;
        }
        if super::dist2_seg(p, a, b) < need2 {
            return false;
        }
    }
    !inside
}

fn tri_clear(t: &DownTri, p: Point2, c: f64, r: f64, r2: f64) -> bool {
    let [x0, y0, x1, y1] = t.bounds;
    if p.x < x0 - r || p.x > x1 + r || p.y < y0 - r || p.y > y1 + r {
        return true;
    }
    if t.min_z >= c {
        return match &t.full_hull {
            Some(poly) => point_clear_of_convex(p, poly, r2),
            None => true,
        };
    }
    let (clipped, cn) = clip_above_xy(t.v, c);
    if cn < 3 {
        return true;
    }
    let (hull, hn) = quantized_hull_4(&clipped, cn);
    hn < 3 || point_clear_of_convex(p, &hull[..hn], r2)
}

impl ShadowIndex {
    pub(super) fn new(facets: &[Triangle]) -> Self {
        let mut tris = Vec::new();
        let mut global_max_z = f64::NEG_INFINITY;
        let mut unread_above = f64::NEG_INFINITY;
        let (mut gx0, mut gy0) = (f64::INFINITY, f64::INFINITY);
        let (mut gx1, mut gy1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);

        for t in facets {
            let v = [t.a, t.b, t.c];
            if v.iter().any(|p| !p.is_finite()) {
                unread_above = f64::INFINITY;
                continue;
            }
            let n = (t.b - t.a).cross(t.c - t.a);
            let max_z = t.a.z.max(t.b.z).max(t.c.z);
            if !n.z.is_finite() || (n.z < 0.0 && v.iter().any(|p| {
                p.x.abs() >= COORD_LIMIT || p.y.abs() >= COORD_LIMIT || p.z.abs() >= COORD_LIMIT
            })) {
                unread_above = unread_above.max(max_z);
                continue;
            }
            if n.z >= 0.0 {
                continue;
            }
            let min_z = t.a.z.min(t.b.z).min(t.c.z);
            let bounds = [
                t.a.x.min(t.b.x).min(t.c.x) - SHADOW_EPS,
                t.a.y.min(t.b.y).min(t.c.y) - SHADOW_EPS,
                t.a.x.max(t.b.x).max(t.c.x) + SHADOW_EPS,
                t.a.y.max(t.b.y).max(t.c.y) + SHADOW_EPS,
            ];
            let xy = [
                Point2::new(t.a.x, t.a.y),
                Point2::new(t.b.x, t.b.y),
                Point2::new(t.c.x, t.c.y),
                Point2::new(0.0, 0.0),
            ];
            let (h, hn) = quantized_hull_4(&xy, 3);
            let full_hull = (hn == 3).then_some([h[0], h[1], h[2]]);
            global_max_z = global_max_z.max(max_z);
            (gx0, gy0) = (gx0.min(bounds[0]), gy0.min(bounds[1]));
            (gx1, gy1) = (gx1.max(bounds[2]), gy1.max(bounds[3]));
            tris.push(DownTri { v, min_z, max_z, bounds, full_hull });
        }

        let count = tris.len();
        if count == 0 {
            return Self {
                tris,
                global_max_z,
                unread_above,
                gx0: 0.0,
                gy0: 0.0,
                gx1: 0.0,
                gy1: 0.0,
                inv_dx: 0.0,
                inv_dy: 0.0,
                nx: 0,
                ny: 0,
                cell_offsets: Vec::new(),
                cell_tris: Vec::new(),
                cell_max_z: Vec::new(),
                large: Vec::new(),
                seen: Vec::new(),
                stamp: 0,
            };
        }

        let span_x = (gx1 - gx0).max(1e-3);
        let span_y = (gy1 - gy0).max(1e-3);
        let target = ((count as f64) / 8.0).clamp(1.0, (MAX_GRID_DIM * MAX_GRID_DIM) as f64);
        let aspect = (span_x / span_y).clamp(1.0 / 64.0, 64.0);
        let nx = (target * aspect).sqrt().round().clamp(1.0, MAX_GRID_DIM as f64) as usize;
        let ny = (target / aspect).sqrt().round().clamp(1.0, MAX_GRID_DIM as f64) as usize;
        let (inv_dx, inv_dy) = (nx as f64 / span_x, ny as f64 / span_y);
        let cells = nx * ny;
        let cell_x = |x: f64| ((x - gx0) * inv_dx).floor().clamp(0.0, (nx - 1) as f64) as usize;
        let cell_y = |y: f64| ((y - gy0) * inv_dy).floor().clamp(0.0, (ny - 1) as f64) as usize;

        let mut counts = vec![0usize; cells];
        let mut large = Vec::new();
        for (ti, t) in tris.iter().enumerate() {
            let (cx0, cx1) = (cell_x(t.bounds[0]), cell_x(t.bounds[2]));
            let (cy0, cy1) = (cell_y(t.bounds[1]), cell_y(t.bounds[3]));
            if (cx1 - cx0 + 1) * (cy1 - cy0 + 1) > LARGE_CELL_SPAN {
                large.push(ti);
            } else {
                for cy in cy0..=cy1 {
                    for cx in cx0..=cx1 {
                        counts[cy * nx + cx] += 1;
                    }
                }
            }
        }

        let mut cell_offsets = Vec::with_capacity(cells + 1);
        let mut total = 0usize;
        for &c in &counts {
            cell_offsets.push(total);
            total += c;
        }
        cell_offsets.push(total);

        let mut write = cell_offsets[..cells].to_vec();
        let mut cell_tris = vec![0usize; total];
        for (ti, t) in tris.iter().enumerate() {
            let (cx0, cx1) = (cell_x(t.bounds[0]), cell_x(t.bounds[2]));
            let (cy0, cy1) = (cell_y(t.bounds[1]), cell_y(t.bounds[3]));
            if (cx1 - cx0 + 1) * (cy1 - cy0 + 1) <= LARGE_CELL_SPAN {
                for cy in cy0..=cy1 {
                    for cx in cx0..=cx1 {
                        let c = cy * nx + cx;
                        cell_tris[write[c]] = ti;
                        write[c] += 1;
                    }
                }
            }
        }

        let by_max_z_desc = |&a: &usize, &b: &usize| tris[b].max_z.total_cmp(&tris[a].max_z);
        large.sort_unstable_by(by_max_z_desc);
        let mut cell_max_z = vec![f64::NEG_INFINITY; cells];
        for c in 0..cells {
            let s = &mut cell_tris[cell_offsets[c]..cell_offsets[c + 1]];
            if !s.is_empty() {
                s.sort_unstable_by(by_max_z_desc);
                cell_max_z[c] = tris[s[0]].max_z;
            }
        }

        Self {
            tris,
            global_max_z,
            unread_above,
            gx0,
            gy0,
            gx1,
            gy1,
            inv_dx,
            inv_dy,
            nx,
            ny,
            cell_offsets,
            cell_tris,
            cell_max_z,
            large,
            seen: vec![0u32; count],
            stamp: 0,
        }
    }

    pub(super) fn validate_plane(&self, z: f64) -> Result<(), &'static str> {
        if !z.is_finite() {
            return Err("overhead shadow has a non-finite level plane");
        }
        if self.unread_above > z + SHADOW_EPS {
            return Err("overhead shadow has a facet outside the supported coordinate range");
        }
        Ok(())
    }

    pub(super) fn clear(&mut self, pts: &[Point2], z: f64, need: f64) -> bool {
        if self.validate_plane(z).is_err()
            || !need.is_finite()
            || pts.iter().any(|p| !(p.x.is_finite() && p.y.is_finite()))
        {
            return false;
        }
        let c = z + SHADOW_EPS;
        if self.tris.is_empty() || self.global_max_z <= c {
            return true;
        }
        let r = need.max(0.0);
        let r2 = r * r;
        let (max_cx, max_cy) = ((self.nx - 1) as f64, (self.ny - 1) as f64);

        for &p in pts {
            let (bx0, bx1, by0, by1) = (p.x - r, p.x + r, p.y - r, p.y + r);
            if bx1 < self.gx0 || bx0 > self.gx1 || by1 < self.gy0 || by0 > self.gy1 {
                continue;
            }
            self.stamp = self.stamp.wrapping_add(1);
            if self.stamp == 0 {
                self.seen.fill(0);
                self.stamp = 1;
            }
            let stamp = self.stamp;

            for &ti in &self.large {
                let t = &self.tris[ti];
                if t.max_z <= c {
                    break;
                }
                if !tri_clear(t, p, c, r, r2) {
                    return false;
                }
            }
            let cx0 = ((bx0 - self.gx0) * self.inv_dx).floor().clamp(0.0, max_cx) as usize;
            let cx1 = ((bx1 - self.gx0) * self.inv_dx).floor().clamp(0.0, max_cx) as usize;
            let cy0 = ((by0 - self.gy0) * self.inv_dy).floor().clamp(0.0, max_cy) as usize;
            let cy1 = ((by1 - self.gy0) * self.inv_dy).floor().clamp(0.0, max_cy) as usize;

            for cy in cy0..=cy1 {
                let row = cy * self.nx;
                for cx in cx0..=cx1 {
                    let cell = row + cx;
                    if self.cell_max_z[cell] <= c {
                        continue;
                    }
                    for &ti in &self.cell_tris[self.cell_offsets[cell]..self.cell_offsets[cell + 1]] {
                        let t = &self.tris[ti];
                        if t.max_z <= c {
                            break;
                        }
                        if self.seen[ti] == stamp {
                            continue;
                        }
                        self.seen[ti] = stamp;
                        if !tri_clear(t, p, c, r, r2) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "contour_shadow_tests.rs"]
mod tests;
