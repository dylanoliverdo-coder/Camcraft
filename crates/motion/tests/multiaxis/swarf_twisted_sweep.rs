//! The flank sweeps of the twisted-ruling suite (`swarf_twisted`,
//! #5793), split out at the 400-line seam: this suite's OWN read of a
//! posted program against the facets - at every move end, and between
//! the move ends - so that it does not rest on the stamp's proof or on
//! the guard's. No tests live here; `swarf_twisted` calls it.
//!
//! Provenance: the closest point of a triangle is the Voronoi-region
//! walk of the standard real-time collision references; a posed move
//! under tool-tip programming runs its tip on the straight line and its
//! axis on the great circle (Shoemake's slerp, 1985) between the stated
//! poses. Written from our own design notes only.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (stamp_twist,
//! stamp_between), through `swarf_twisted`.
//! Lane shape (M4.4): helpers only.

use camcraft_motion::cl::{is_vertical, MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};

use super::swarf_twisted::{deg_between, p3, R};

/// The closest point of a triangle to `p`.
fn closest(p: Point3, t: &Triangle) -> Point3 {
    let (a, b, c) = (t.a, t.b, t.c);
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return p3(a.x + ab.x * v, a.y + ab.y * v, a.z + ab.z * v);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return p3(a.x + ac.x * w, a.y + ac.y * w, a.z + ac.z * w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return p3(b.x + (c.x - b.x) * w, b.y + (c.y - b.y) * w, b.z + (c.z - b.z) * w);
    }
    let den = 1.0 / (va + vb + vc);
    let (v, w) = (vb * den, vc * den);
    p3(a.x + ab.x * v + ac.x * w, a.y + ab.y * v + ac.y * w, a.z + ab.z * v + ac.z * w)
}

/// The nearest facet to `p`: (distance, facet index).
fn nearest(p: Point3, soup: &Soup) -> (f64, usize) {
    let mut best = (f64::INFINITY, 0usize);
    for (i, (f, (c, rad))) in soup.facets.iter().zip(&soup.balls).enumerate() {
        if (p - *c).dot(p - *c).sqrt() - rad >= best.0 {
            continue;
        }
        let q = closest(p, f);
        let d = (p - q).dot(p - q).sqrt();
        if d < best.0 {
            best = (d, i);
        }
    }
    best
}

/// The facets with a bounding sphere each, so the sweep skips the far
/// ones.
struct Soup<'a> {
    facets: &'a [Triangle],
    balls: Vec<(Point3, f64)>,
}

fn soup(facets: &[Triangle]) -> Soup<'_> {
    let balls = facets
        .iter()
        .map(|f| {
            let c = p3((f.a.x + f.b.x + f.c.x) / 3.0, (f.a.y + f.b.y + f.c.y) / 3.0, (f.a.z + f.b.z + f.c.z) / 3.0);
            let rad = [f.a, f.b, f.c].iter().map(|v| (*v - c).dot(*v - c).sqrt()).fold(0.0, f64::max);
            (c, rad)
        })
        .collect();
    Soup { facets, balls }
}

/// What the flank sweep of one program read.
pub(super) struct Swept {
    /// Cutting moves that hold a pose off upright.
    pub(super) posed: usize,
    /// The posed moves swept (every `stride`-th move of the program).
    pub(super) swept: usize,
    /// Swept poses on a side facet that lie within 18 degrees of its
    /// true ruling (the lift ladder's ten and the read's own error).
    pub(super) on_ruling: usize,
    /// The deepest a swept flank column stands in the part, mm.
    pub(super) deepest: f64,
}

/// The flank proof of this suite, not the stamp's: for every `stride`-th
/// posed cut, the ball centre is the tip lifted R along the pose, and
/// the column above it is walked every quarter millimetre over `reach`
/// against the facets themselves. A column that stands more than
/// `tol` inside the part fails the test with the move's number.
pub(super) fn sweep(facets: &[Triangle], exact: &[Option<Point3>], path: &Toolpath, tol: f64, stride: usize, reach: f64) -> Swept {
    let soup = soup(facets);
    let mut out = Swept { posed: 0, swept: 0, on_ruling: 0, deepest: 0.0 };
    let mut held = [0.0, 0.0, 1.0];
    for (k, m) in path.moves.iter().enumerate() {
        if let Some(a) = m.axis {
            held = a;
        }
        if m.kind == MoveKind::Rapid || is_vertical(&held) {
            continue;
        }
        out.posed += 1;
        assert!(held[2] >= -1e-9, "move {k}: a pose under the horizon, {held:?}");
        if k % stride != 0 {
            continue;
        }
        out.swept += 1;
        let a = p3(held[0], held[1], held[2]);
        let centre = p3(m.to.x + R * a.x, m.to.y + R * a.y, m.to.z + R * a.z);
        let (d0, fi) = nearest(centre, &soup);
        assert!(d0 > R - tol - 1e-6, "move {k}: the ball stands {d0:.4} from the part");
        let n = (reach / 0.25).ceil() as usize;
        for j in 1..=n {
            let s = 0.25 * j as f64;
            let q = p3(centre.x + a.x * s, centre.y + a.y * s, centre.z + a.z * s);
            let (d, _) = nearest(q, &soup);
            out.deepest = out.deepest.max(R - d);
            assert!(
                d > R - tol - 1e-6,
                "move {k}: the flank stands {:.4} mm in the blade, {s:.2} mm up the pose {held:?}",
                R - d
            );
        }
        if exact[fi].is_some_and(|ex| (d0 - R).abs() < tol && deg_between(a, ex) < 18.0) {
            out.on_ruling += 1;
        }
    }
    out
}

/// What the sweep between the move ends of one program read.
pub(super) struct Between {
    /// The posed cuts swept between their ends.
    pub(super) swept: usize,
    /// The widest pose turn of a swept cut, degrees.
    pub(super) widest: f64,
    /// The deepest a flank column stands in the part between two move
    /// ends, mm.
    pub(super) deepest: f64,
}

/// The flank BETWEEN the ends of the posed cuts, by this suite's own
/// sweep: the control's model of a posed move - the tip on the straight
/// line between the two stated tips, the axis on the great circle
/// between the two stated poses at a uniform rate. Every `stride`-th
/// cut that leans at either end is read at interior times no more than
/// half a millimetre of tip travel and one degree of turn apart, and at
/// each the column from the ball centre is walked every quarter
/// millimetre over `reach`. A column more than `tol` inside the part
/// (and the guard's own slack of a tenth of a micron, doubled) fails
/// the test with the move's number and the time.
pub(super) fn sweep_between(facets: &[Triangle], path: &Toolpath, tol: f64, stride: usize, reach: f64) -> Between {
    let soup = soup(facets);
    let mut out = Between { swept: 0, widest: 0.0, deepest: 0.0 };
    let mut held = [0.0, 0.0, 1.0];
    for (k, m) in path.moves.iter().enumerate() {
        let (a0, a1) = (held, m.axis.unwrap_or(held));
        held = a1;
        if m.kind == MoveKind::Rapid || (is_vertical(&a0) && is_vertical(&a1)) || k % stride != 0 {
            continue;
        }
        assert!(m.arc.is_none(), "move {k}: a posed cut is an arc");
        let (p0, p1) = (p3(a0[0], a0[1], a0[2]), p3(a1[0], a1[1], a1[2]));
        let th = p0.dot(p1).clamp(-1.0, 1.0).acos();
        let travel = (m.to - m.from).dot(m.to - m.from).sqrt();
        let nt = (travel / 0.5).max(th.to_degrees()).ceil().max(2.0) as usize;
        out.swept += 1;
        out.widest = out.widest.max(th.to_degrees());
        for i in 1..nt {
            let t = i as f64 / nt as f64;
            let (w0, w1) = if th < 1e-9 { (1.0 - t, t) } else { (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin()) };
            let a = p3(w0 * p0.x + w1 * p1.x, w0 * p0.y + w1 * p1.y, w0 * p0.z + w1 * p1.z);
            let tip = p3(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t, m.from.z + (m.to.z - m.from.z) * t);
            let n = (reach / 0.25).ceil() as usize;
            for j in 0..=n {
                let s = R + 0.25 * j as f64;
                let (d, _) = nearest(p3(tip.x + a.x * s, tip.y + a.y * s, tip.z + a.z * s), &soup);
                out.deepest = out.deepest.max(R - d);
                assert!(
                    d > R - tol - 2e-4,
                    "move {k}: at {t:.2} of the move the flank stands {:.4} mm in the blade, {:.2} mm up the pose",
                    R - d,
                    s - R
                );
            }
        }
    }
    out
}
