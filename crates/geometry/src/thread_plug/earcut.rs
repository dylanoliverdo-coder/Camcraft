//! Plane polygon fill for the thread plug (#6374 S5): an outer loop with
//! holes is joined into one loop by bridge edges and cut into triangles by
//! ear clipping, with the loop vertices only. Provenance: Meisters 1975
//! (two ears theorem) and Eberly 2002 ("Triangulation by Ear Clipping",
//! hole bridges); our own code. Every loop is bounded: a fill that finds no
//! ear or no bridge returns `None`, never spins.

pub(crate) type P2 = [f64; 2];

fn orient(a: P2, b: P2, c: P2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Signed area (positive for a counter-clockwise loop).
pub(crate) fn area(p: &[P2]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum::<f64>() * 0.5
}

/// Even-odd test: `q` strictly inside the loop `p`.
pub(crate) fn inside(p: &[P2], q: P2) -> bool {
    let n = p.len();
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if q[0] < x {
                odd = !odd;
            }
        }
    }
    odd
}

fn on_segment(a: P2, b: P2, q: P2) -> bool {
    q[0] >= a[0].min(b[0]) && q[0] <= a[0].max(b[0]) && q[1] >= a[1].min(b[1]) && q[1] <= a[1].max(b[1])
}

/// The closed segments `ab` and `cd` meet (touching counts).
fn meet(a: P2, b: P2, c: P2, d: P2) -> bool {
    let (o1, o2, o3, o4) = (orient(a, b, c), orient(a, b, d), orient(c, d, a), orient(c, d, b));
    if ((o1 > 0.0 && o2 < 0.0) || (o1 < 0.0 && o2 > 0.0)) && ((o3 > 0.0 && o4 < 0.0) || (o3 < 0.0 && o4 > 0.0)) {
        return true;
    }
    (o1 == 0.0 && on_segment(a, b, c))
        || (o2 == 0.0 && on_segment(a, b, d))
        || (o3 == 0.0 && on_segment(c, d, a))
        || (o4 == 0.0 && on_segment(c, d, b))
}

fn point_segment(q: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let (ex, ey) = (a[0] + t * dx - q[0], a[1] + t * dy - q[1]);
    (ex * ex + ey * ey).sqrt()
}

/// The least distance between the sides of two closed loops.
pub(crate) fn loop_distance(p: &[P2], q: &[P2]) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        for j in 0..q.len() {
            let (c, d) = (q[j], q[(j + 1) % q.len()]);
            if meet(a, b, c, d) {
                return 0.0;
            }
            best = best.min(point_segment(a, c, d)).min(point_segment(b, c, d));
            best = best.min(point_segment(c, a, b)).min(point_segment(d, a, b));
        }
    }
    best
}

/// `q` lies in the open interior wedge at `v` of a loop that runs a -> v -> b
/// with its inside on the left.
fn in_wedge(a: P2, v: P2, b: P2, q: P2) -> bool {
    if orient(a, v, b) > 0.0 { orient(a, v, q) > 0.0 && orient(v, b, q) > 0.0 } else { orient(a, v, q) > 0.0 || orient(v, b, q) > 0.0 }
}

/// Join the holes (clockwise) into the outer loop (counter-clockwise).
fn bridge(pts: &[P2], mut ring: Vec<usize>, mut holes: Vec<Vec<usize>>) -> Option<Vec<usize>> {
    let max_x = |h: &Vec<usize>| h.iter().map(|&i| pts[i][0]).fold(f64::NEG_INFINITY, f64::max);
    holes.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    for hi in 0..holes.len() {
        let hole = &holes[hi];
        let m = (0..hole.len()).max_by(|&a, &b| pts[hole[a]][0].total_cmp(&pts[hole[b]][0]))?;
        let pm = pts[hole[m]];
        let (hp, hn) = (pts[hole[(m + hole.len() - 1) % hole.len()]], pts[hole[(m + 1) % hole.len()]]);
        let mut cand: Vec<usize> = (0..ring.len()).collect();
        let d2 = |i: usize| (pts[ring[i]][0] - pm[0]).powi(2) + (pts[ring[i]][1] - pm[1]).powi(2);
        cand.sort_by(|&a, &b| d2(a).total_cmp(&d2(b)));
        let n = ring.len();
        let ok = |r: usize| -> bool {
            let pv = pts[ring[r]];
            if pv == pm || !in_wedge(pts[ring[(r + n - 1) % n]], pv, pts[ring[(r + 1) % n]], pm) || !in_wedge(hp, pm, hn, pv) {
                return false;
            }
            let blocked = |a: P2, b: P2| a != pv && b != pv && a != pm && b != pm && meet(pm, pv, a, b);
            let ring_hit = (0..n).any(|i| blocked(pts[ring[i]], pts[ring[(i + 1) % n]]));
            let hole_hit = holes[hi..].iter().any(|h| (0..h.len()).any(|i| blocked(pts[h[i]], pts[h[(i + 1) % h.len()]])));
            !ring_hit && !hole_hit
        };
        let r = cand.into_iter().find(|&r| ok(r))?;
        let mut joined = Vec::with_capacity(ring.len() + hole.len() + 2);
        joined.extend_from_slice(&ring[..=r]);
        joined.extend((0..=hole.len()).map(|k| hole[(m + k) % hole.len()]));
        joined.push(ring[r]);
        joined.extend_from_slice(&ring[r + 1..]);
        ring = joined;
    }
    Some(ring)
}

/// Fill the outer loop (counter-clockwise) with its holes (clockwise);
/// triangles are counter-clockwise, indices into `pts`.
pub(crate) fn triangulate(pts: &[P2], outer: Vec<usize>, holes: Vec<Vec<usize>>) -> Option<Vec<[usize; 3]>> {
    let ring = bridge(pts, outer, holes)?;
    let n = ring.len();
    if n < 3 {
        return None;
    }
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let p = |i: usize| pts[ring[i]];
    let mut out = Vec::with_capacity(n);
    let (mut left, mut cur, mut fails) = (n, 0usize, 0usize);
    while left > 3 {
        let (a, b, c) = (prev[cur], cur, next[cur]);
        if is_ear(&p, &prev, &next, a, b, c) {
            out.push([ring[a], ring[b], ring[c]]);
            next[a] = c;
            prev[c] = a;
            left -= 1;
            fails = 0;
        } else {
            fails += 1;
            if fails > left {
                return None;
            }
        }
        cur = c;
    }
    let (a, c) = (prev[cur], next[cur]);
    if !strictly_convex(p(a), p(cur), p(c)) {
        return None;
    }
    out.push([ring[a], ring[cur], ring[c]]);
    Some(out)
}

fn len2(u: P2, v: P2) -> f64 {
    (v[0] - u[0]).powi(2) + (v[1] - u[1]).powi(2)
}

/// Convex with a turn of more than about 1e-9 rad: a flatter ear would be
/// a sliver.
fn strictly_convex(a: P2, b: P2, c: P2) -> bool {
    orient(a, b, c) > 1e-9 * len2(a, b).max(len2(b, c))
}

fn is_ear(p: &dyn Fn(usize) -> P2, prev: &[usize], next: &[usize], a: usize, b: usize, c: usize) -> bool {
    let (pa, pb, pc) = (p(a), p(b), p(c));
    if !strictly_convex(pa, pb, pc) {
        return false;
    }
    let mut k = next[c];
    while k != a {
        let q = p(k);
        // Only a reflex or flat vertex can lie in an ear.
        if q != pa && q != pb && q != pc && orient(p(prev[k]), q, p(next[k])) <= 0.0 && orient(pa, pb, q) >= 0.0 && orient(pb, pc, q) >= 0.0 && orient(pc, pa, q) >= 0.0 {
            return false;
        }
        k = next[k];
    }
    true
}
