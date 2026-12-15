//! The swept flank proof of a posed move (#6232): the flute's column is
//! proved in air to the plan's tolerance for the WHOLE move, not only at
//! its two ends. Two proved end poses say nothing of the poses between
//! them: on a twisted blade a feed that turned 24 deg stood its flank
//! 0.3 mm in the part at its midpoint, with both ends clear.
//!
//! The model of the move is the control's under tool-tip programming:
//! the tip runs the straight line between the two stated tips, and the
//! axis turns on the great circle between the two stated poses at a
//! uniform rate (slerp), both over the same time. The column at time
//! `t` is `X(s, t) = tip(t) + (r + s) a(t)`, `s >= 0` from the ball
//! centre.
//!
//! The proof cuts the swept surface into cells `[s0, s1] x [t0, t1]`.
//! The four corners of a cell span a bilinear patch, read as its two
//! triangles. Every point of the true sweep in the cell stands within
//! `e` of the triangles, and every triangle point within `e` of the
//! sweep, where
//!
//! - `X` is linear in `s`, so the `s` direction carries no error;
//! - along `t`, a slerp of turn `th` leaves its chord by `th^2 / 8` at
//!   most (the linear interpolation bound with `|a''| = th^2`), scaled
//!   by the lever `r + s1`;
//! - the bilinear patch leaves its two triangles by a quarter of its
//!   twist `(s1 - s0) |a(t1) - a(t0)|`.
//!
//! So a cell whose triangles stand `g` from the mesh is proved when
//! `g - e` holds the floor `r - tol` (less [`SLACK`]), and it is in the
//! part when `g + e` falls short of it. A cell neither proved nor in is
//! halved along its longer extent; a move that spends its budget is not
//! proved, and the caller fails closed. The distance of a triangle to a
//! facet is the exact triangle-triangle distance of `stamp_sweep`, so
//! no edge or vertex of the part hides between samples.
//!
//! Provenance: the linear-interpolation error bound and the bilinear
//! patch's twist are textbook numerical analysis and CAGD; slerp is
//! Shoemake's (1985) great-circle interpolation; tool-tip (RTCP)
//! motion is standard multi-axis practice. Our own design notes; no
//! vendor material consulted.

use crate::cl::{is_vertical, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::avoid::Shank;
use super::retip::UP;
use super::stamp_flank::unit_axis;
use super::stamp_pose::Mesh;
use super::stamp_rapid::{rapid_proved, rapid_refusal};
use super::stamp_sweep::tri_tri_gap;

/// The most cells one move's proof may read; a move that needs more is
/// not proved.
const MAX_CELLS: usize = 1 << 14;

/// The proof's own slack under the floor (mm): a tenth of a micron,
/// under the project's micron lattice. A cell decides once its error
/// falls under half of it, so a pose proved at the floor exactly does
/// not spend the budget on its own tangency.
pub(super) const SLACK: f64 = 1e-4;

/// The verdict of one move's sweep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sweep {
    /// Every point of the swept column holds the floor.
    Clear,
    /// The swept column stands at least `depth` mm past the tolerance at
    /// time `t` of the move (0 at its start, 1 at its end).
    In { depth: f64, t: f64 },
    /// The budget ran out (or the input was not finite) before a
    /// verdict: not proved.
    Unproved,
}

/// One posed move: the tip and the axis at its start and at its end.
#[derive(Clone, Copy, Debug)]
pub(super) struct Motion {
    pub(super) tip0: Point3,
    pub(super) a0: [f64; 3],
    pub(super) tip1: Point3,
    pub(super) a1: [f64; 3],
}

fn add(p: Point3, d: [f64; 3], s: f64) -> Point3 {
    Point3::new(p.x + d[0] * s, p.y + d[1] * s, p.z + d[2] * s)
}

fn dist(p: Point3, q: Point3) -> f64 {
    let d = p - q;
    d.dot(d).max(0.0).sqrt()
}

fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos()
}

/// The axis at time `t`: the slerp of `a0` to `a1` (turn `th`).
fn slerp(a0: [f64; 3], a1: [f64; 3], th: f64, t: f64) -> [f64; 3] {
    if th < 1e-9 {
        return a0;
    }
    let (w0, w1) = (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin());
    [w0 * a0[0] + w1 * a1[0], w0 * a0[1] + w1 * a1[1], w0 * a0[2] + w1 * a1[2]]
}

/// The most the true sweep of one cell leaves its two triangles: the
/// slerp's chord error over the cell's turn `thc` at its longest
/// `lever`, plus a quarter of the patch's `twist` (module doc).
fn cell_error(lever: f64, thc: f64, twist: f64) -> f64 {
    lever * thc * thc / 8.0 + twist / 4.0
}

/// Prove the swept column of `m` (ball radius `r`) in air to `tol` on
/// `facets` (with their boxes and the whole shell's `bounds`).
pub(super) fn sweep_proved(
    m: Motion,
    r: f64,
    tol: f64,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    bounds: &[f64; 6],
) -> Sweep {
    let finite = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !(unit_axis(m.a0) && unit_axis(m.a1) && finite(m.tip0) && finite(m.tip1) && r.is_finite() && r > 0.0) {
        return Sweep::Unproved;
    }
    let tol = if tol.is_finite() { tol.max(0.0) } else { return Sweep::Unproved };
    let floor = (r - tol).max(1e-6);
    let th = angle(m.a0, m.a1);
    // An axis pair a half turn apart has no one great circle.
    if th > std::f64::consts::PI - 1e-6 {
        return Sweep::Unproved;
    }
    let tip = |t: f64| {
        Point3::new(
            m.tip0.x + (m.tip1.x - m.tip0.x) * t,
            m.tip0.y + (m.tip1.y - m.tip0.y) * t,
            m.tip0.z + (m.tip1.z - m.tip0.z) * t,
        )
    };
    let at = |s: f64, t: f64| {
        let a = slerp(m.a0, m.a1, th, t);
        (add(tip(t), a, r + s), a)
    };
    // The column ends where it leaves the shell (the facets' box grown by
    // the floor) for every t: past the farthest shell corner from the
    // first centre, plus the most the centre moves.
    let c0 = add(m.tip0, m.a0, r);
    let moved = dist(m.tip0, m.tip1) + r * th;
    let mut reach = 0.0f64;
    for k in 0..8 {
        let q = Point3::new(
            if k & 1 == 0 { bounds[0] - floor } else { bounds[3] + floor },
            if k & 2 == 0 { bounds[1] - floor } else { bounds[4] + floor },
            if k & 4 == 0 { bounds[2] - floor } else { bounds[5] + floor },
        );
        reach = reach.max(dist(c0, q));
    }
    let len = reach + moved;
    if !len.is_finite() {
        return Sweep::Unproved;
    }
    let mut stack: Vec<[f64; 4]> = vec![[0.0, len, 0.0, 1.0]];
    let mut cells = 0usize;
    while let Some([s0, s1, t0, t1]) = stack.pop() {
        cells += 1;
        if cells > MAX_CELLS {
            return Sweep::Unproved;
        }
        let (p00, b0) = at(s0, t0);
        let (p10, b1) = at(s0, t1);
        let (p01, _) = at(s1, t0);
        let (p11, _) = at(s1, t1);
        let thc = th * (t1 - t0);
        let twist = (s1 - s0) * dist(Point3::new(b0[0], b0[1], b0[2]), Point3::new(b1[0], b1[1], b1[2]));
        let e = cell_error(r + s1, thc, twist);
        let cap = floor + e + 1.0;
        let g = cell_gap(&[p00, p10, p11, p01], facets, boxes, bounds, cap);
        if !(g.is_finite() && e.is_finite()) {
            return Sweep::Unproved;
        }
        if g - e >= floor - SLACK {
            continue;
        }
        if g + e < floor - SLACK || e < SLACK * 0.5 {
            // In the part: the depth past the tolerance the triangles
            // prove, at the cell's middle time.
            return Sweep::In { depth: (floor - g - e).max(0.0), t: (t0 + t1) * 0.5 };
        }
        let ext_t = dist(p00, p10).max(dist(p01, p11));
        let ext_s = s1 - s0;
        if ext_s >= ext_t {
            let sm = (s0 + s1) * 0.5;
            stack.push([s0, sm, t0, t1]);
            stack.push([sm, s1, t0, t1]);
        } else {
            let tm = (t0 + t1) * 0.5;
            stack.push([s0, s1, t0, tm]);
            stack.push([s0, s1, tm, t1]);
        }
    }
    Sweep::Clear
}

/// The distance from the cell's two triangles (`q` in patch order) to
/// the nearest facet, no more than `cap`; a NaN read is zero (fails
/// closed).
fn cell_gap(q: &[Point3; 4], facets: &[Triangle], boxes: &[[f64; 6]], bounds: &[f64; 6], cap: f64) -> f64 {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for c in q {
        for (i, x) in [c.x, c.y, c.z].into_iter().enumerate() {
            lo[i] = lo[i].min(x);
            hi[i] = hi[i].max(x);
        }
    }
    let gap = |bx: &[f64; 6]| (0..3).map(|i| (bx[i] - hi[i]).max(lo[i] - bx[i + 3]).max(0.0).powi(2)).sum::<f64>().sqrt();
    // A cell the whole shell stands `cap` from reads no facet.
    if gap(bounds) >= cap {
        return cap;
    }
    let halves = [[q[0], q[1], q[2]], [q[0], q[2], q[3]]];
    let mut best = cap;
    for (f, bx) in facets.iter().zip(boxes) {
        if gap(bx) >= best {
            continue;
        }
        let tri = [f.a, f.b, f.c];
        for h in &halves {
            let d = tri_tri_gap(h, &tri);
            if d.is_nan() {
                return 0.0;
            }
            best = best.min(d);
        }
    }
    best
}

/// The refusal of a posed move whose swept flank is not proved; `after`
/// says what the law tried first.
pub(super) fn between_refusal(mv: usize, v: Sweep, m: Motion, tol: f64, after: &str) -> GenError {
    let turn = angle(m.a0, m.a1).to_degrees();
    let what = match v {
        Sweep::In { depth, t } => format!("stands at least {depth:.3} mm past the tolerance {tol} near {t:.2} of the move"),
        _ => format!("is not proved in air to the tolerance {tol}"),
    };
    GenError::Invalid(format!(
        "swarf flank between its move ends at move {mv} (tip {:.3}, {:.3}, {:.3} to {:.3}, {:.3}, {:.3}, \
         pose turn {turn:.1} deg): the flute {what}, {after} - refused: a posed move is proved for its \
         whole length, not only at its ends",
        m.tip0.x, m.tip0.y, m.tip0.z, m.tip1.x, m.tip1.y, m.tip1.z
    ))
}

/// What the refusal of a leaning arc says the law tried.
const ARC: &str = "on the linked path (the move is an arc, and the sweep proof reads a straight tip line only)";

/// The axis-aligned box of each facet (non-finite vertices propagate as NaN).
pub(super) fn facet_boxes(facets: &[Triangle]) -> Vec<[f64; 6]> {
    let finite = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    facets
        .iter()
        .map(|f| {
            if !(finite(f.a) && finite(f.b) && finite(f.c)) {
                return [f64::NAN; 6];
            }
            [
                f.a.x.min(f.b.x.min(f.c.x)),
                f.a.y.min(f.b.y.min(f.c.y)),
                f.a.z.min(f.b.z.min(f.c.z)),
                f.a.x.max(f.b.x.max(f.c.x)),
                f.a.y.max(f.b.y.max(f.c.y)),
                f.a.z.max(f.b.z.max(f.c.z)),
            ]
        })
        .collect()
}

/// The swept flank guard of a finished swarf path (#6232): every move
/// that holds a lean at either end - the links' retracts, swings and
/// plunges included - is proved between its ends: a cut by
/// [`sweep_proved`], a rapid by the rapid model of `stamp_rapid`
/// (#6264). The first move not proved refuses the path by name; a cut
/// arc that holds a lean at either end is never proved. A move stating
/// no pose holds the pose before it (the modal law); the opening pose
/// is upright. `stack` is the tool a rapid turn is proved for.
pub(super) fn guard_between(path: &Toolpath, facets: &[Triangle], r: f64, tol: f64, stack: &Shank) -> Result<(), GenError> {
    let boxes = facet_boxes(facets);
    let mesh = Mesh::new(facets, &boxes);
    let mut held = UP;
    for (i, mv) in path.moves.iter().enumerate() {
        let a1 = mv.axis.unwrap_or(held);
        let m = Motion { tip0: mv.from, a0: held, tip1: mv.to, a1 };
        held = a1;
        if is_vertical(&m.a0) && is_vertical(&m.a1) {
            continue;
        }
        // #6264: a rapid is not a cut - the tip-linear model is not its
        // path - so it is proved under the rapid model of `stamp_rapid`.
        if mv.kind == MoveKind::Rapid {
            if rapid_proved(m, r, tol, stack, &mesh) != Sweep::Clear {
                return Err(rapid_refusal(i, m, tol));
            }
            continue;
        }
        // A curved move is not its chord: the sweep's model is a straight
        // tip line, and a shelf over the arc stands clear of the chord's
        // sweep. No arc is proved under a leaning pose - it fails closed.
        if mv.arc.is_some() {
            return Err(between_refusal(i, Sweep::Unproved, m, tol, ARC));
        }
        let v = sweep_proved(m, r, tol, mesh.facets, mesh.boxes, &mesh.bounds);
        if v != Sweep::Clear {
            return Err(between_refusal(i, v, m, tol, "on the linked path"));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "stamp_between_tests.rs"]
mod tests;
