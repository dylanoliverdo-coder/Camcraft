//! Spatial index for cross-section clearance checks in `contour_depth` (#6452).
//!
//! Curved STEP sections can carry thousands of short arc-chord segments per
//! loop, and `contour_depth` tests every sample point of a contour ring
//! against the section at up to `MAX_FLANK_PROBES` (256) vertex planes per
//! level. Indexing sections with `> SMALL_EDGE_LIMIT` segments into a 2D
//! uniform segment grid (for `dist2_seg >= need2`) and 1D Y-slabs (for exact
//! even-odd ray containment matching `Region::contains`) turns `O(|pts| * |E|)`
//! scans into `O(|pts|)` without changing any containment or distance verdict.
//!
//! Provenance: textbook 2D uniform-grid segment broad-phase and 1D Y-interval
//! slab ray-crossing index; no vendor material consulted.

use crate::geo2d::{Point2, Region};

use super::dist2_seg;

const SMALL_EDGE_LIMIT: usize = 64;
const MAX_GRID_DIM: usize = 128;
const Y_SLABS: usize = 64;
const LARGE_CELL_SPAN: usize = 64;

#[derive(Clone, Copy)]
struct Seg {
    a: Point2,
    b: Point2,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

/// Cross-section indexed for fast point-clear-of-region queries.
pub(super) struct IndexedSection {
    segs: Vec<Seg>,
    bounds: [f64; 4],
    grid: Option<SegGrid>,
}

struct SegGrid {
    gx0: f64,
    gy0: f64,
    inv_dx: f64,
    inv_dy: f64,
    nx: usize,
    ny: usize,
    cell_offsets: Vec<usize>,
    cell_segs: Vec<usize>,
    large: Vec<usize>,
    slab_inv_dy: f64,
    slab_offsets: Vec<usize>,
    slab_segs: Vec<usize>,
}

impl IndexedSection {
    pub(super) fn new(section: Region) -> Self {
        let total: usize = section.loops().iter().map(|l| l.points().len()).sum();
        let mut segs = Vec::with_capacity(total);
        let (mut gx0, mut gy0) = (f64::INFINITY, f64::INFINITY);
        let (mut gx1, mut gy1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);

        for l in section.loops() {
            let q = l.points();
            let n = q.len();
            for i in 0..n {
                let (a, b) = (q[i], q[(i + 1) % n]);
                let (x0, x1) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
                let (y0, y1) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
                (gx0, gy0) = (gx0.min(x0), gy0.min(y0));
                (gx1, gy1) = (gx1.max(x1), gy1.max(y1));
                segs.push(Seg { a, b, x0, y0, x1, y1 });
            }
        }

        let grid = (segs.len() > SMALL_EDGE_LIMIT).then(|| SegGrid::build(&segs, gx0, gy0, gx1, gy1));
        Self { segs, bounds: [gx0, gy0, gx1, gy1], grid }
    }

    #[cfg(test)]
    pub(super) fn large_len(&self) -> usize {
        self.grid.as_ref().map_or(0, |g| g.large.len())
    }

    /// Exact equivalent of `contour_depth::clear_of(&section, pts, need2)`:
    /// true iff every point in `pts` lies outside the section and at squared
    /// distance `>= need.max(0.0)^2` from every boundary edge.
    pub(super) fn clear(&self, pts: &[Point2], need: f64) -> bool {
        if !need.is_finite() || pts.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
            return false;
        }
        if self.segs.is_empty() {
            return true;
        }
        let r = need.max(0.0);
        let need2 = r * r;
        let [gx0, gy0, gx1, gy1] = self.bounds;
        match &self.grid {
            None => {
                for &p in pts {
                    if p.x < gx0 - r || p.x > gx1 + r || p.y < gy0 - r || p.y > gy1 + r {
                        continue;
                    }
                    let mut inside = false;
                    for s in &self.segs {
                        if p.y >= s.y0 && p.y < s.y1 {
                            let x_at = s.a.x + (p.y - s.a.y) * (s.b.x - s.a.x) / (s.b.y - s.a.y);
                            if p.x < x_at {
                                inside = !inside;
                            }
                        }
                        if p.x >= s.x0 - r
                            && p.x <= s.x1 + r
                            && p.y >= s.y0 - r
                            && p.y <= s.y1 + r
                            && dist2_seg(p, s.a, s.b) < need2
                        {
                            return false;
                        }
                    }
                    if inside {
                        return false;
                    }
                }
                true
            }
            Some(g) => {
                for &p in pts {
                    if p.x < gx0 - r || p.x > gx1 + r || p.y < gy0 - r || p.y > gy1 + r {
                        continue;
                    }
                    if p.x >= gx0 && p.x <= gx1 && p.y >= gy0 && p.y < gy1 && g.contains(&self.segs, p) {
                        return false;
                    }
                    if !g.dist_clear(&self.segs, p, r, need2) {
                        return false;
                    }
                }
                true
            }
        }
    }
}

impl SegGrid {
    fn build(segs: &[Seg], gx0: f64, gy0: f64, gx1: f64, gy1: f64) -> Self {
        let span_x = (gx1 - gx0).max(1e-3);
        let span_y = (gy1 - gy0).max(1e-3);
        let target = ((segs.len() as f64) / 8.0).clamp(1.0, (MAX_GRID_DIM * MAX_GRID_DIM) as f64);
        let aspect = (span_x / span_y).clamp(1.0 / 64.0, 64.0);
        let nx = (target * aspect).sqrt().round().clamp(1.0, MAX_GRID_DIM as f64) as usize;
        let ny = (target / aspect).sqrt().round().clamp(1.0, MAX_GRID_DIM as f64) as usize;
        let (inv_dx, inv_dy) = (nx as f64 / span_x, ny as f64 / span_y);
        let cells = nx * ny;
        let cell_x = |x: f64| ((x - gx0) * inv_dx).floor().clamp(0.0, (nx - 1) as f64) as usize;
        let cell_y = |y: f64| ((y - gy0) * inv_dy).floor().clamp(0.0, (ny - 1) as f64) as usize;

        let mut counts = vec![0usize; cells];
        let mut large = Vec::new();
        for (si, s) in segs.iter().enumerate() {
            let (cx0, cx1) = (cell_x(s.x0), cell_x(s.x1));
            let (cy0, cy1) = (cell_y(s.y0), cell_y(s.y1));
            if (cx1 - cx0 + 1) * (cy1 - cy0 + 1) > LARGE_CELL_SPAN {
                large.push(si);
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
        let mut cell_segs = vec![0usize; total];
        for (si, s) in segs.iter().enumerate() {
            let (cx0, cx1) = (cell_x(s.x0), cell_x(s.x1));
            let (cy0, cy1) = (cell_y(s.y0), cell_y(s.y1));
            if (cx1 - cx0 + 1) * (cy1 - cy0 + 1) <= LARGE_CELL_SPAN {
                for cy in cy0..=cy1 {
                    for cx in cx0..=cx1 {
                        let c = cy * nx + cx;
                        cell_segs[write[c]] = si;
                        write[c] += 1;
                    }
                }
            }
        }

        // 1D Y-slabs for O(1) exact ray-crossing containment.
        let slab_inv_dy = Y_SLABS as f64 / span_y;
        let slab_y = |y: f64| ((y - gy0) * slab_inv_dy).floor().clamp(0.0, (Y_SLABS - 1) as f64) as usize;
        let mut scounts = vec![0usize; Y_SLABS];
        for s in segs {
            if s.y0 < s.y1 {
                for c in &mut scounts[slab_y(s.y0)..=slab_y(s.y1)] {
                    *c += 1;
                }
            }
        }
        let mut slab_offsets = Vec::with_capacity(Y_SLABS + 1);
        let mut stotal = 0usize;
        for &c in &scounts {
            slab_offsets.push(stotal);
            stotal += c;
        }
        slab_offsets.push(stotal);
        let mut swrite = slab_offsets[..Y_SLABS].to_vec();
        let mut slab_segs = vec![0usize; stotal];
        for (si, s) in segs.iter().enumerate() {
            if s.y0 < s.y1 {
                for w in &mut swrite[slab_y(s.y0)..=slab_y(s.y1)] {
                    slab_segs[*w] = si;
                    *w += 1;
                }
            }
        }

        Self {
            gx0,
            gy0,
            inv_dx,
            inv_dy,
            nx,
            ny,
            cell_offsets,
            cell_segs,
            large,
            slab_inv_dy,
            slab_offsets,
            slab_segs,
        }
    }

    fn contains(&self, segs: &[Seg], p: Point2) -> bool {
        let yb = ((p.y - self.gy0) * self.slab_inv_dy).floor().clamp(0.0, (Y_SLABS - 1) as f64) as usize;
        let mut inside = false;
        for &si in &self.slab_segs[self.slab_offsets[yb]..self.slab_offsets[yb + 1]] {
            let s = &segs[si];
            if p.y >= s.y0 && p.y < s.y1 {
                let x_at = s.a.x + (p.y - s.a.y) * (s.b.x - s.a.x) / (s.b.y - s.a.y);
                if p.x < x_at {
                    inside = !inside;
                }
            }
        }
        inside
    }

    fn dist_clear(&self, segs: &[Seg], p: Point2, r: f64, need2: f64) -> bool {
        for &si in &self.large {
            let s = &segs[si];
            if p.x >= s.x0 - r
                && p.x <= s.x1 + r
                && p.y >= s.y0 - r
                && p.y <= s.y1 + r
                && dist2_seg(p, s.a, s.b) < need2
            {
                return false;
            }
        }
        let cx0 = ((p.x - r - self.gx0) * self.inv_dx).floor().clamp(0.0, (self.nx - 1) as f64) as usize;
        let cx1 = ((p.x + r - self.gx0) * self.inv_dx).floor().clamp(0.0, (self.nx - 1) as f64) as usize;
        let cy0 = ((p.y - r - self.gy0) * self.inv_dy).floor().clamp(0.0, (self.ny - 1) as f64) as usize;
        let cy1 = ((p.y + r - self.gy0) * self.inv_dy).floor().clamp(0.0, (self.ny - 1) as f64) as usize;
        for cy in cy0..=cy1 {
            let row = cy * self.nx;
            for cx in cx0..=cx1 {
                let c = row + cx;
                for &si in &self.cell_segs[self.cell_offsets[c]..self.cell_offsets[c + 1]] {
                    let s = &segs[si];
                    if p.x >= s.x0 - r
                        && p.x <= s.x1 + r
                        && p.y >= s.y0 - r
                        && p.y <= s.y1 + r
                        && dist2_seg(p, s.a, s.b) < need2
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
}
