//! Boundary chains and their helix lines (#6374 S2, plan 6.3 steps 1-3).
//! A chain is a run of mesh sides between a flank face and a crest or root
//! face, walked along the mesh (never sorted by height). Each chain is
//! fitted alone by least squares to `s = s0 + k theta`. Provenance: the
//! circular helix and the ordinary least-squares line, from any
//! numerical-methods text.

use std::collections::{BTreeMap, BTreeSet};

use super::candidates::Group;
use super::vec3::{dot, radial, sub};
use super::{MIN_CHAIN_SPAN_RAD, MeshIndex, ThreadInput};
use crate::P3;

/// One walked chain: on the root (`hi`) or on the crest, its vertices in
/// walk order.
pub(crate) struct Chain {
    pub hi: bool,
    pub verts: Vec<u32>,
}

/// The chains of one candidate; `None` when a vertex has more than two
/// chain sides or a chain closes on itself (not a helix edge).
pub(crate) fn collect(input: &ThreadInput<'_>, mesh: &MeshIndex, g: &Group) -> Option<Vec<Chain>> {
    let mut lo: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut hi: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &f in &g.flanks {
        let Some(tris) = mesh.face_tris.get(f as usize) else { continue };
        for &t in tris {
            let Some(tri) = input.triangles.get(t as usize) else { continue };
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                let Some(pair) = mesh.sides.get(&(a.min(b), a.max(b))) else { continue };
                let other = MeshIndex::face_of(input, if pair[0] == t { pair[1] } else { pair[0] });
                let bucket = if g.hi.contains(&other) {
                    &mut hi
                } else if g.lo.contains(&other) {
                    &mut lo
                } else {
                    continue;
                };
                bucket.entry(a).or_default().push(b);
                bucket.entry(b).or_default().push(a);
            }
        }
    }
    let mut out = walk(&lo, false)?;
    out.extend(walk(&hi, true)?);
    Some(out)
}

fn walk(adj: &BTreeMap<u32, Vec<u32>>, hi: bool) -> Option<Vec<Chain>> {
    if adj.values().any(|n| n.len() > 2) {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (&start, next) in adj {
        if next.len() != 1 || seen.contains(&start) {
            continue;
        }
        let mut verts = vec![start];
        seen.insert(start);
        let mut at = start;
        while let Some(&n) = adj.get(&at).and_then(|ns| ns.iter().find(|v| !seen.contains(*v))) {
            seen.insert(n);
            verts.push(n);
            at = n;
        }
        out.push(Chain { hi, verts });
    }
    // A vertex that no open walk reached is on a closed loop.
    if seen.len() != adj.len() {
        return None;
    }
    Some(out)
}

/// The helix line of one chain.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineFit {
    /// `ds / dtheta`; positive for a right-hand helix.
    pub k: f64,
    /// `s` at `theta = 0`.
    pub s0: f64,
    pub max_residual: f64,
    /// The turned angle of the chain (radians).
    pub span: f64,
}

/// The `(theta, s, r)` of each chain vertex about the axis, with `theta`
/// unwrapped along the walk.
pub(crate) fn samples(input: &ThreadInput<'_>, c: &Chain, g: &Group, e1: P3, e2: P3) -> Vec<(f64, f64, f64)> {
    let mut out: Vec<(f64, f64, f64)> = Vec::with_capacity(c.verts.len());
    for &v in &c.verts {
        let Some(&p) = input.positions.get(v as usize) else { continue };
        let (r, s) = radial(p, g.origin, g.dir);
        let w = sub(p, g.origin);
        let raw = dot(w, e2).atan2(dot(w, e1));
        let theta = match out.last() {
            Some(&(prev, _, _)) => {
                let tau = std::f64::consts::TAU;
                let step = (raw - prev).rem_euclid(tau);
                prev + if step > std::f64::consts::PI { step - tau } else { step }
            }
            None => raw,
        };
        out.push((theta, s, r));
    }
    out
}

/// The least-squares line `s = s0 + k theta` of the samples; `None` when
/// the chain is too short or turns too little to give a lead.
pub(crate) fn fit(samples: &[(f64, f64, f64)]) -> Option<LineFit> {
    if samples.len() < 3 {
        return None;
    }
    let (lo, hi) = samples.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), s| (l.min(s.0), h.max(s.0)));
    let span = hi - lo;
    if span.is_nan() || span < MIN_CHAIN_SPAN_RAD {
        return None;
    }
    let n = samples.len() as f64;
    let mt = samples.iter().map(|s| s.0).sum::<f64>() / n;
    let ms = samples.iter().map(|s| s.1).sum::<f64>() / n;
    let (sxy, sxx) = samples
        .iter()
        .fold((0.0, 0.0), |(xy, xx), s| (xy + (s.0 - mt) * (s.1 - ms), xx + (s.0 - mt) * (s.0 - mt)));
    if sxx.is_nan() || sxx <= 0.0 {
        return None;
    }
    let k = sxy / sxx;
    let s0 = ms - k * mt;
    let max_residual = samples.iter().map(|s| (s.1 - s0 - k * s.0).abs()).fold(0.0, f64::max);
    if !(k.is_finite() && s0.is_finite() && max_residual.is_finite()) {
        return None;
    }
    Some(LineFit { k, s0, max_residual, span })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_reads_an_exact_line() {
        let pts: Vec<(f64, f64, f64)> = (0..40).map(|i| {
            let t = i as f64 * 0.3 - 2.0;
            (t, 1.5 + 0.2 * t, 4.0)
        }).collect();
        let f = fit(&pts).expect("an exact line fits");
        assert!((f.k - 0.2).abs() < 1e-12 && (f.s0 - 1.5).abs() < 1e-12);
        assert!(f.max_residual < 1e-12);
    }

    #[test]
    fn two_root_edges_in_one_fit_fail_the_residual() {
        // An M8x1.25 root flat is P/8 wide: one line through both edges
        // misses by about half of it.
        let k = 1.25 / std::f64::consts::TAU;
        let pts: Vec<(f64, f64, f64)> = (0..200)
            .map(|i| {
                let t = i as f64 * 0.2;
                (t, k * t + if i % 2 == 0 { 0.0 } else { 1.25 / 8.0 }, 4.0)
            })
            .collect();
        let f = fit(&pts).expect("a line fits");
        assert!(f.max_residual > crate::thread_detect::FIT_RESIDUAL_MM, "{}", f.max_residual);
    }

    fn adj(pairs: &[(u32, u32)]) -> BTreeMap<u32, Vec<u32>> {
        let mut m: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &(a, b) in pairs {
            m.entry(a).or_default().push(b);
            m.entry(b).or_default().push(a);
        }
        m
    }

    #[test]
    fn walk_follows_open_chains() {
        let got = walk(&adj(&[(1, 2), (2, 3), (7, 8)]), true).expect("two open chains");
        let verts: Vec<Vec<u32>> = got.iter().map(|c| c.verts.clone()).collect();
        assert_eq!(verts, vec![vec![1, 2, 3], vec![7, 8]]);
    }

    #[test]
    fn walk_refuses_a_branch() {
        // A T: every vertex is reachable from an end, but one has three sides.
        assert!(walk(&adj(&[(1, 2), (2, 3), (2, 4)]), true).is_none());
    }

    #[test]
    fn walk_refuses_a_closed_loop_beside_an_open_chain() {
        assert!(walk(&adj(&[(1, 2), (2, 3), (3, 1), (5, 6)]), false).is_none());
    }

    #[test]
    fn fit_refuses_a_short_or_flat_chain() {
        assert!(fit(&[(0.0, 0.0, 1.0), (0.1, 0.0, 1.0)]).is_none());
        let short: Vec<(f64, f64, f64)> = (0..10).map(|i| (i as f64 * 0.1, 0.0, 1.0)).collect();
        assert!(fit(&short).is_none(), "0.9 rad is under the minimum span");
        let nan = [(0.0, f64::NAN, 1.0), (1.0, 0.0, 1.0), (2.0, 0.0, 1.0)];
        assert!(fit(&nan).is_none());
    }
}
