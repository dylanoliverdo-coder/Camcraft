//! Provenance: #3035 tree-chunked union and strictly-convex fast path for `Region::union_all`.

use clipper2_rust::{FillRule, Path64, Paths64, union_subjects_64};

/// True when a quantized closed path is strictly CCW convex (all turns
/// strictly positive) with a single local y-minimum (winding 1), so it cannot
/// cross itself or contain collinear/duplicate vertices.
pub(super) fn is_simple_convex_ccw(path: &Path64) -> bool {
    let n = path.len();
    if n < 3 {
        return false;
    }
    let mut y_minima = 0usize;
    for i in 0..n {
        let o = path[(i + n - 1) % n];
        let a = path[i];
        let b = path[(i + 1) % n];
        let dx1 = i128::from(a.x) - i128::from(o.x);
        let dy1 = i128::from(a.y) - i128::from(o.y);
        let dx2 = i128::from(b.x) - i128::from(a.x);
        let dy2 = i128::from(b.y) - i128::from(a.y);
        if dx1 * dy2 - dy1 * dx2 <= 0 {
            return false;
        }
        if dy1 <= 0 && dy2 > 0 {
            y_minima += 1;
            if y_minima > 1 {
                return false;
            }
        }
    }
    y_minima == 1
}

/// Fuse complete unit regions in spatially sorted tree chunks:
/// each unit keeps its own outers and holes paired together so
/// partial unions never orphan a hole or stall on disjoint loops.
pub(super) fn fuse_units(mut units: Vec<Paths64>) -> Paths64 {
    if units.is_empty() {
        return Vec::new();
    }
    if units.len() > 512 {
        units.sort_by_key(|u| {
            u.first()
                .and_then(|p| p.first())
                .map_or((0, 0), |pt| (pt.x, pt.y))
        });
        let mut first_round = true;
        while units.len() > 8 {
            let chunk_size = if first_round { 32 } else { 8 };
            first_round = false;
            let mut next = Vec::with_capacity(units.len() / chunk_size + 1);
            for chunk in units.chunks(chunk_size) {
                let total: usize = chunk.iter().map(|u| u.len()).sum();
                let mut combined = Vec::with_capacity(total);
                for u in chunk {
                    combined.extend(u.iter().cloned());
                }
                let merged = union_subjects_64(&combined, FillRule::NonZero);
                if !merged.is_empty() {
                    next.push(merged);
                }
            }
            units = next;
        }
        if units.len() == 1 {
            return units.pop().unwrap_or_default();
        }
    }
    let total: usize = units.iter().map(|u| u.len()).sum();
    let mut flat = Vec::with_capacity(total);
    for u in units {
        flat.extend(u);
    }
    union_subjects_64(&flat, FillRule::NonZero)
}
