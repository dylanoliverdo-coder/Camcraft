//! The pose and arc read of the swept-ball guard (#2824, split out
//! of `rotary_flow_guard` for the 400-line law, #6461): the ball
//! center a move's tip and pose state, the worst drift of that
//! center while the controller blends one pose into the next, the
//! sagitta an arc move's chords can carry, the blended pose at a
//! fraction of a move, and the refusal's word for a move kind. Moved
//! verbatim - the proof reads them exactly as before.
//!
//! Provenance: the interpolated-axis bound is elementary vector
//! geometry; the sagitta law is the codebase's own (`Move::segments3`).
//! No vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

/// The ball center a move's tip and pose state (the pivot law, the
/// inverse of `retip::tip_of`).
pub(super) fn center(tip: Point3, pose: [f64; 3], r: f64) -> Point3 {
    Point3::new(
        tip.x + pose[0] * r,
        tip.y + pose[1] * r,
        tip.z + pose[2] * r,
    )
}

/// The worst sideways drift of the ball center when the controller
/// blends the unit pose `p0` into `p1`: `r * (1 - cos(theta / 2))`.
pub(super) fn axis_drift(p0: [f64; 3], p1: [f64; 3], r: f64) -> f64 {
    let c = (p0[0] * p1[0] + p0[1] * p1[1] + p0[2] * p1[2]).clamp(-1.0, 1.0);
    // cos(theta / 2) = sqrt((1 + cos theta) / 2)
    r * (1.0 - (0.5 * (1.0 + c)).sqrt())
}

/// The sagitta an arc move's `segments3` chords can carry, read from
/// the arc itself and from the chord count the tessellation ACTUALLY
/// made - the codebase's one sagitta law, the read `machining2d`'s
/// chain room and `cl::rotary` make before they split: a circle's
/// chords stand off by `2 r sin^2(step/4)` over the per-chord sweep
/// `step`; where the end radii differ (`arc_chords`' thread ramp) the
/// radius runs linear in the sweep and a chord stays within
/// `hypot(radius, 2|dr|/sweep) * step^2/8`. The count comes off
/// `segments3`'s own output, so the chord cap's coarsening is read
/// too: a tolerance small enough to bind `MAX_ARC_CHORDS` gets the
/// true - larger - deviation, never the budget it asked for. A
/// degenerate arc is one straight chord and carries none; a non-finite
/// arc read is NaN, which fails every clearance test closed and
/// refuses the move by name.
pub(super) fn arc_dev(m: &Move, chords: usize) -> f64 {
    let Some(arc) = m.arc else {
        return 0.0;
    };
    let (radius, sweep) = arc.radius_sweep(m.from, m.to);
    if !(radius.is_finite() && sweep.is_finite() && arc.center.x.is_finite() && arc.center.y.is_finite()) {
        return f64::NAN;
    }
    if sweep <= 0.0 {
        return 0.0; // degenerate: one straight chord, the proof is exact
    }
    let (cu, cv) = arc.plane.center_uv(arc.center);
    let end_radius = |at: Point3| {
        let (u, v, _) = arc.plane.uvw(at);
        ((u - cu).powi(2) + (v - cv).powi(2)).sqrt()
    };
    let change = (end_radius(m.to) - end_radius(m.from)).abs();
    let step = sweep / chords.max(1) as f64;
    if change > 0.0 {
        radius.hypot(2.0 * change / sweep) * step * step / 8.0
    } else {
        2.0 * radius * (step / 4.0).sin().powi(2)
    }
}

/// The unit pose the controller holds at fraction `t` of a move's
/// pose blend: the linear blend of `p0` into `p1`, normalized (the
/// module header's own blend law). `None` when the blend degenerates -
/// a half-turn pivot, whose ball center swings a whole radius; the
/// caller demands that radius.
pub(super) fn pose_at(p0: [f64; 3], p1: [f64; 3], t: f64) -> Option<[f64; 3]> {
    let l = [
        p0[0] + (p1[0] - p0[0]) * t,
        p0[1] + (p1[1] - p0[1]) * t,
        p0[2] + (p1[2] - p0[2]) * t,
    ];
    let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
    (n.is_finite() && n > 1e-12).then_some([l[0] / n, l[1] / n, l[2] / n])
}

/// What a move does, in the refusal's words.
pub(super) fn what(k: MoveKind) -> &'static str {
    match k {
        MoveKind::Rapid => "rapid",
        MoveKind::Plunge => "plunge",
        _ => "feed move",
    }
}
