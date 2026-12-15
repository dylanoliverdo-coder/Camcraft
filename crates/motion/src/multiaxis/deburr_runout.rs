//! The run-out of a Multi-Axis Deburr piece past its kept ends (#5638).
//!
//! A piece stops at a stretch end inside a picked edge segment where the
//! next stretch was skipped. The cone at that end is round: it cuts the
//! same requested chamfer wedge a short way past the end (the clearance
//! law excuses exactly that wedge along the whole segment,
//! `deburr_clear::in_break`). The declared break must cover that cut,
//! or the stock verdict reads the chamfer's own run-out as a gouge.
//!
//! The law. In the chamfer plane's frame of `deburr_pose` (tip `T` on the
//! plane, generatrix `g`, outward normal `n`, half-angle `h`), a point
//! `T + xi g + zeta g' + eta n` with `g'` the in-plane normal of `g` lies
//! in the infinite cone only if `zeta^2 <= 2 xi eta tan h + eta^2 (tan^2 h - 1)`.
//! A point of the declared cap at `lambda` past the end, `sigma` across and
//! `eta` above the chamfer plane (`|sigma| <= chord / 2`, `0 <= eta <= depth`)
//! has `xi = flank / 2 + sigma cos l + lambda sin l` and
//! `zeta = lambda cos l - sigma sin l` for a lean `l` along the travel.
//! Bounding each term over the cap gives one quadratic in `lambda`, whose
//! larger root is an upper bound of the reach of every cut: the cone, its
//! sweeps along its own axis (entry and exit), and the shank above it all
//! lie in that infinite cone. Earlier passes have a smaller setback, so a
//! shallower plane: the bound of the final setback covers them.
//!
//! The run-out is declared only along the end's own edge segment and no
//! further than that bound, with the end's own frame: the same requested
//! wedge, never a different face or the next segment.
//!
//! Provenance: cone and plane tangency geometry (a quadric's tangent
//! plane along a generatrix), our own derivation; machine-tool handbook
//! chamfer geometry. No vendor material consulted.

use crate::cl::{BreakFrame, EdgeBreak};
use crate::geometry::Point3;

use super::deburr_pose::{add, dot, scale, sub, unit, Cross, Lean, Pose};

/// A run-out shorter than this, mm, is not declared: its segment tangent
/// would carry more roundoff than the record's frame law allows.
const MIN_RUNOUT: f64 = 1e-3;

/// The farthest any cut of `pose` reaches past the end, along the travel
/// unit `u`, inside the declared cap of setback `s`. `None` for a pose or
/// cap the law cannot bound.
pub(super) fn reach(lean: &Lean, cr: &Cross, s: f64, pose: &Pose, u: Point3) -> Option<f64> {
    let (sin_l, cos_l) = (dot(pose.g, u), dot(pose.g, cr.c));
    let (half, depth, flank, tan_h) = (0.5 * cr.chord(s), cr.depth(s), lean.flank, lean.half.tan());
    let aa = cos_l * cos_l;
    let bb = sin_l.abs() * (half + depth * tan_h);
    let k = depth * tan_h * (flank + 2.0 * half) + depth * depth * (tan_h * tan_h - 1.0).max(0.0);
    let ok = [aa, bb, k, half, depth, flank, tan_h].iter().all(|v| v.is_finite() && *v >= 0.0);
    if !ok || aa <= 1e-12 {
        return None;
    }
    let lambda = (bb + (bb * bb + aa * k).sqrt()) / aa;
    lambda.is_finite().then_some(lambda)
}

/// The point past the end `b`, along the travel unit `u`, where the
/// run-out of `pose` stops: no further than `reach` and no further than
/// the end of `edge`, the mesh segment `b` lies on. `None` where the end
/// is the segment's own end or the run-out is too short to declare.
pub(super) fn past(lean: &Lean, cr: &Cross, s: f64, pose: &Pose, b: Point3, u: Point3, edge: (Point3, Point3)) -> Option<Point3> {
    let u = unit(u)?;
    let room = dot(sub(edge.0, b), u).max(dot(sub(edge.1, b), u));
    let run = reach(lean, cr, s, pose, u)?.min(room);
    (run.is_finite() && run >= MIN_RUNOUT).then(|| add(b, scale(u, run))).filter(|p| p.is_finite())
}

/// `plain` with the run-out of each end, `[start, end]`, added as one
/// more segment of the end's own frame. Where the longer record is not
/// sane, the plain record stands: the run-out never costs the piece.
pub(super) fn extended(plain: EdgeBreak, ends: [Option<(Point3, BreakFrame)>; 2]) -> EdgeBreak {
    let mut out = plain.clone();
    let Some(volume) = out.volume.as_mut() else { return plain };
    if let Some((p, f)) = ends[0] {
        out.edge.insert(0, p);
        volume.frames.insert(0, f);
    }
    if let Some((p, f)) = ends[1] {
        out.edge.push(p);
        volume.frames.push(f);
    }
    if out.is_sane() {
        out
    } else {
        plain
    }
}
