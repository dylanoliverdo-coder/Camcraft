//! Closed-solid verification, component interval union, and cell witness
//! clipping for milling hidden-rest stock reading (#5617).
//!
//! Provenance: standard edge-manifold closed-shell topology (matching
//! `verify::stock_top_shell`), 1-D interval union/difference, and
//! Sutherland-Hodgman 2-D triangle-rectangle clipping; nothing from vendor
//! binaries.

use std::collections::HashMap;

use crate::geometry::{Point3, Triangle};
use crate::solid_rest::{Claim, Crossings, crossings_from_claims};

/// One stock facet's ray claim tagged with its verified closed component id.
#[derive(Clone, Copy)]
pub(super) struct StockClaim {
    pub(super) comp: u32,
    pub(super) claim: Claim,
}

type Key = [u64; 3];
type EdgeUses = (Option<usize>, Option<usize>, u32);

fn vert_key(p: Point3) -> Key {
    let b = |v: f64| if v == 0.0 { 0.0f64.to_bits() } else { v.to_bits() };
    [b(p.x), b(p.y), b(p.z)]
}

fn find_root(parent: &mut [usize], mut x: usize) -> usize {
    while let Some(&up) = parent.get(x) {
        if up == x {
            break;
        }
        let grand = parent.get(up).copied().unwrap_or(up);
        if let Some(slot) = parent.get_mut(x) {
            *slot = grand;
        }
        x = up;
    }
    x
}

/// Partition `facets` into edge-connected closed, outward-oriented 2-manifold
/// components. Returns `None` (fail closed) if the mesh is empty, has any
/// non-finite or degenerate facet, has any open/non-manifold/flipped edge, or
/// if any component has non-positive signed volume.
pub(super) fn verified_components(facets: &[Triangle]) -> Option<Vec<u32>> {
    if facets.is_empty() {
        return None;
    }
    let mut edges: HashMap<(Key, Key), EdgeUses> = HashMap::with_capacity(facets.len() * 2);
    for (i, t) in facets.iter().enumerate() {
        if !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
            return None;
        }
        let k = [vert_key(t.a), vert_key(t.b), vert_key(t.c)];
        if k[0] == k[1] || k[1] == k[2] || k[2] == k[0] {
            return None;
        }
        let n = (t.b - t.a).cross(t.c - t.a);
        let n2 = n.dot(n);
        if !n2.is_finite() || n2 <= 0.0 {
            return None;
        }
        for j in 0..3 {
            let (a, b) = (k[j], k[(j + 1) % 3]);
            let (lo, hi, forward) = if a < b { (a, b, true) } else { (b, a, false) };
            let e = edges.entry((lo, hi)).or_insert((None, None, 0));
            e.2 += 1;
            let slot = if forward { &mut e.0 } else { &mut e.1 };
            if slot.is_some() {
                return None;
            }
            *slot = Some(i);
        }
    }
    let mut parent: Vec<usize> = (0..facets.len()).collect();
    for &(f, b, uses) in edges.values() {
        let (Some(f), Some(b)) = (f, b) else { return None };
        if uses != 2 {
            return None;
        }
        let (rf, rb) = (find_root(&mut parent, f), find_root(&mut parent, b));
        if rf != rb
            && let Some(slot) = parent.get_mut(rf)
        {
            *slot = rb;
        }
    }
    let mut root_to_id: HashMap<usize, u32> = HashMap::new();
    let mut comp_ids = Vec::with_capacity(facets.len());
    let mut volumes: Vec<f64> = Vec::new();
    for (i, t) in facets.iter().enumerate() {
        let r = find_root(&mut parent, i);
        let id = *root_to_id.entry(r).or_insert_with(|| {
            let next = volumes.len() as u32;
            volumes.push(0.0);
            next
        });
        volumes[id as usize] += t.a.dot(t.b.cross(t.c));
        comp_ids.push(id);
    }
    if volumes.iter().any(|&v| !v.is_finite() || v <= 0.0) {
        return None;
    }
    Some(comp_ids)
}

/// Mathematical union of occupied Z-intervals inside `(hi, roof)` across all
/// stock components present in `claims`. Returns `None` if `roof` is
/// non-finite or any component's crossings are `Crossings::Open`.
pub(super) fn union_intervals(claims: &[StockClaim], hi: f64, roof: f64) -> Option<Vec<(f64, f64)>> {
    if !roof.is_finite() {
        return None;
    }
    if roof <= hi || claims.is_empty() {
        return Some(Vec::new());
    }
    let first = claims[0].comp;
    let single = claims.iter().all(|c| c.comp == first);
    let mut raw: Vec<(f64, f64)> = Vec::new();
    if single {
        let buf: Vec<Claim> = claims.iter().map(|c| c.claim).collect();
        push_component_intervals(&buf, hi, roof, &mut raw)?;
    } else {
        let mut sorted: Vec<StockClaim> = claims.to_vec();
        sorted.sort_unstable_by_key(|c| c.comp);
        let mut buf: Vec<Claim> = Vec::new();
        let mut i = 0;
        while i < sorted.len() {
            let cid = sorted[i].comp;
            buf.clear();
            while i < sorted.len() && sorted[i].comp == cid {
                buf.push(sorted[i].claim);
                i += 1;
            }
            push_component_intervals(&buf, hi, roof, &mut raw)?;
        }
    }
    Some(merge_intervals(raw))
}

fn push_component_intervals(
    claims: &[Claim],
    hi: f64,
    roof: f64,
    out: &mut Vec<(f64, f64)>,
) -> Option<()> {
    let Crossings::Paired(sz) = crossings_from_claims(claims) else {
        return None;
    };
    for c in sz.as_chunks::<2>().0 {
        let lo = c[0].max(hi);
        let up = c[1].min(roof);
        if up > lo {
            out.push((lo, up));
        }
    }
    Some(())
}

fn merge_intervals(mut iv: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if iv.len() <= 1 {
        return iv;
    }
    iv.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut merged: Vec<(f64, f64)> = Vec::with_capacity(iv.len());
    let (mut cur_lo, mut cur_hi) = iv[0];
    for &(lo, up) in &iv[1..] {
        if lo <= cur_hi {
            cur_hi = cur_hi.max(up);
        } else {
            merged.push((cur_lo, cur_hi));
            cur_lo = lo;
            cur_hi = up;
        }
    }
    merged.push((cur_lo, cur_hi));
    merged
}

pub(super) fn intervals_length(iv: &[(f64, f64)]) -> f64 {
    iv.iter().map(|&(a, b)| (b - a).max(0.0)).sum()
}

/// Total length of `stock` (sorted, disjoint intervals) outside `part_z`
/// (paired part crossings).
pub(super) fn subtract_part_intervals(stock: &[(f64, f64)], part_z: &[f64]) -> f64 {
    if stock.is_empty() {
        return 0.0;
    }
    let part_raw: Vec<(f64, f64)> = part_z
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|c| c[1] > c[0])
        .map(|c| (c[0], c[1]))
        .collect();
    if part_raw.is_empty() {
        return intervals_length(stock);
    }
    let part = merge_intervals(part_raw);
    let mut total = 0.0;
    let mut j = 0usize;
    for &(mut lo, hi) in stock {
        while j < part.len() && part[j].1 <= lo {
            j += 1;
        }
        let mut k = j;
        while k < part.len() && part[k].0 < hi {
            if part[k].0 > lo {
                total += part[k].0 - lo;
            }
            lo = lo.max(part[k].1);
            if lo >= hi {
                break;
            }
            k += 1;
        }
        if lo < hi {
            total += hi - lo;
        }
    }
    total
}

/// Interior witness `(wx, wy)` of `triangle_xy(a, b, c) ∩ [x0, x1] x [y0, y1]`,
/// or `None` if the triangle is vertical in XY or the intersection has zero area.
pub(super) fn cell_witness(
    a: &Point3,
    b: &Point3,
    c: &Point3,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) -> Option<(f64, f64)> {
    let d = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let span = (b.x - a.x)
        .abs()
        .max((c.x - a.x).abs())
        .max((b.y - a.y).abs())
        .max((c.y - a.y).abs());
    if !d.is_finite() || !span.is_finite() || d.abs() <= 1e-12 * span.max(1.0) * span.max(1.0) {
        return None;
    }
    let mut poly = [(0.0, 0.0); 8];
    let mut tmp = [(0.0, 0.0); 8];
    poly[0] = (a.x, a.y);
    poly[1] = (b.x, b.y);
    poly[2] = (c.x, c.y);
    let mut n = 3usize;
    n = clip_halfplane(&poly[..n], &mut tmp, |p| p.0 >= x0, |p, q| {
        let t = (x0 - p.0) / (q.0 - p.0);
        (x0, p.1 + t * (q.1 - p.1))
    });
    n = clip_halfplane(&tmp[..n], &mut poly, |p| p.0 <= x1, |p, q| {
        let t = (x1 - p.0) / (q.0 - p.0);
        (x1, p.1 + t * (q.1 - p.1))
    });
    n = clip_halfplane(&poly[..n], &mut tmp, |p| p.1 >= y0, |p, q| {
        let t = (y0 - p.1) / (q.1 - p.1);
        (p.0 + t * (q.0 - p.0), y0)
    });
    n = clip_halfplane(&tmp[..n], &mut poly, |p| p.1 <= y1, |p, q| {
        let t = (y1 - p.1) / (q.1 - p.1);
        (p.0 + t * (q.0 - p.0), y1)
    });
    if n < 3 {
        return None;
    }
    let mut area2 = 0.0;
    let (mut sx, mut sy) = (0.0, 0.0);
    for i in 0..n {
        let p = poly[i];
        let q = poly[(i + 1) % n];
        area2 += p.0 * q.1 - q.0 * p.1;
        sx += p.0;
        sy += p.1;
    }
    if !area2.is_finite() || area2.abs() <= 1e-18 {
        return None;
    }
    let (wx, wy) = (sx / n as f64, sy / n as f64);
    (wx.is_finite() && wy.is_finite()).then_some((wx, wy))
}

fn clip_halfplane(
    src: &[(f64, f64)],
    dst: &mut [(f64, f64); 8],
    inside: impl Fn((f64, f64)) -> bool,
    intersect: impl Fn((f64, f64), (f64, f64)) -> (f64, f64),
) -> usize {
    if src.is_empty() {
        return 0;
    }
    let mut out = 0usize;
    let mut prev = src[src.len() - 1];
    let mut prev_in = inside(prev);
    for &curr in src {
        let curr_in = inside(curr);
        if curr_in {
            if !prev_in && out < dst.len() {
                dst[out] = intersect(prev, curr);
                out += 1;
            }
            if out < dst.len() {
                dst[out] = curr;
                out += 1;
            }
        } else if prev_in && out < dst.len() {
            dst[out] = intersect(prev, curr);
            out += 1;
        }
        prev = curr;
        prev_in = curr_in;
    }
    out
}
