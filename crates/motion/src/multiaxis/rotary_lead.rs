//! The tangential lead of the rotary pass kinds (#6762): the shared
//! lead module. Rotary Flow rides it now; Rotary Guided's passes are
//! emitted by the same [`Emitter`](super::rotary_flow_emit::Emitter)
//! and take the same [`Leads`](super::rotary_lead_drive::Leads) driver
//! in its own slice.
//!
//! The lead is named like the 2D Contour's `Lead::Tangential` and keeps
//! its radius law: a HALF circle of `radius`, tangent to the pass at the
//! join. The tool comes down to `2 * radius` off the pass start, moves
//! parallel to the pass (backwards), curves over and meets the pass
//! start still moving along it; the lead-out mirrors it at the pass end.
//! The half circle lies in the plane of the pass's own tangent and the
//! station radial at the join (the tool axis there), so it rises off the
//! skin the way the radial plunge does, and the tool holds one pose
//! through it: the rotary axis does not turn during a lead.
//!
//! Every lead is read by the swept-ball law the whole-program proof
//! reads (`rotary_flow_guard::prove_path`: the ball radius less the
//! oracle's float allowance, plus the drift of the pose between the two
//! ends of each chord), and it must stay at or under the hop cylinder.
//! A lead that is not proven is not written: the pass keeps its plunge
//! or its lift, and the caller's notes name the pass and the reason.
//!
//! Provenance: the half-circle tangential lead of 2D contouring (this
//! codebase's own `Lead::Tangential`), set into the plane of the pass
//! tangent and the radial of 4-axis rotary milling from general
//! machining practice. No vendor material consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::rotary_flow_frame::cyl_of;
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_guard_sweep::axis_drift;
use super::rotary_flow_pass::TOUCH;
use super::rotary_flow_unwrap::Basis;

#[cfg(test)]
#[path = "rotary_lead_tests.rs"]
mod tests;

/// The chord cap of one lead half circle.
const MAX_CHORDS: usize = 512;

/// How a rotary pass enters and leaves the cut where a Lift hop joins
/// it: the first pass, the last pass and every pass a Lift hop links.
/// A link that stays in the cut (a spiral seam or ramp) takes no lead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RotaryLead {
    /// The radial plunge in and the radial lift out - the program every
    /// rotary pass rode before #6762.
    #[default]
    None,
    /// A half circle of `radius`, mm, tangent to the pass at its start
    /// and at its end (the 2D Contour's tangential lead law): the tool
    /// stands `2 * radius` off the pass where the lead begins.
    Tangential { radius: f64 },
}

impl RotaryLead {
    /// The door's read: a tangential radius that is not finite or not
    /// above 0 is refused by name.
    pub fn validate(&self, kind: &str) -> Result<(), GenError> {
        match *self {
            RotaryLead::None => Ok(()),
            RotaryLead::Tangential { radius } if radius.is_finite() && radius > 0.0 => Ok(()),
            RotaryLead::Tangential { radius } => Err(GenError::Invalid(format!(
                "{kind}: the tangential lead radius must be a finite number above 0 mm, not \
                 {radius} - set a radius, or turn the lead off"
            ))),
        }
    }

    /// The tangential radius, or `None` with the lead off.
    pub fn radius(&self) -> Option<f64> {
        match *self {
            RotaryLead::None => None,
            RotaryLead::Tangential { radius } => Some(radius),
        }
    }
}

pub(super) fn add(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

pub(super) fn scale(a: Point3, s: f64) -> Point3 {
    Point3::new(a.x * s, a.y * s, a.z * s)
}

fn unit(a: Point3) -> Option<Point3> {
    let l = a.dot(a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| scale(a, 1.0 / l))
}

/// The half circle of a lead at the `join` station, chorded within
/// `tol`: `t` is the pass's travel at the join, `axis` the tool axis
/// (the station radial) there. The circle lies in the plane of the two,
/// its centre `radius` off the join on the side of the axis, so it is
/// tangent to the pass at the join and rises `2 * radius` off it.
///
/// `into` (a lead-in) runs from the top, moving against `t`, down to the
/// join, arriving along `t`; the points end ON `join`, bit for bit. A
/// lead-out runs from the join (not listed) up to the top. `Err` names
/// why no circle stands: a travel along the axis, or a degenerate read.
pub(super) fn half_circle(
    join: Point3,
    t: Point3,
    axis: [f64; 3],
    radius: f64,
    tol: f64,
    into: bool,
) -> Result<Vec<Point3>, String> {
    let n = Point3::new(axis[0], axis[1], axis[2]);
    let t = unit(t).ok_or("the pass has no travel at its end")?;
    // The in-plane normal of the travel, on the side of the tool axis.
    let m = unit(n - scale(t, n.dot(t))).ok_or("the pass runs along the tool axis at its end")?;
    let tol = tol.clamp(1e-6 * radius, radius);
    let step = 2.0 * (1.0 - tol / radius).clamp(-1.0, 1.0).acos();
    let chords = if step > 1e-9 { (std::f64::consts::PI / step).ceil() as usize } else { MAX_CHORDS };
    let chords = chords.clamp(4, MAX_CHORDS);
    let centre = add(join, scale(m, radius));
    // Lead-in phi: 0 (top, moving -t) to PI (the join, moving +t);
    // lead-out the mirror: the join, moving +t, to the top.
    let at = |phi: f64| {
        let (s, c) = phi.sin_cos();
        if into {
            add(centre, add(scale(m, radius * c), scale(t, -radius * s)))
        } else {
            add(centre, add(scale(m, -radius * c), scale(t, radius * s)))
        }
    };
    let mut pts: Vec<Point3> = Vec::with_capacity(chords + 1);
    let first = usize::from(!into);
    for j in first..=chords {
        pts.push(at(std::f64::consts::PI * j as f64 / chords as f64));
    }
    if into && let Some(last) = pts.last_mut() {
        *last = join;
    }
    if pts.iter().all(|q| q.is_finite()) {
        Ok(pts)
    } else {
        Err("the lead circle does not read finite".into())
    }
}

/// The lead's fit: every point of the circle stands at or under the hop
/// cylinder (`hop`, a ball-centre radius), or the reason it does not.
pub(super) fn fits(ax: &Axis, basis: &Basis, pts: &[Point3], radius: f64, hop: f64) -> Result<(), String> {
    for q in pts {
        let (_, _, rho) = cyl_of(ax, basis, *q);
        let Some(rho) = rho else {
            return Err("the lead circle crosses the axis line".into());
        };
        if rho.is_nan() || rho > hop + 1e-9 {
            return Err(format!(
                "a {radius:.3} mm radius rises to R {rho:.3} mm, over the hop cylinder at R {hop:.3} mm - \
                 the radius does not fit under the hop"
            ));
        }
    }
    Ok(())
}

/// The swept-ball read of one lead, the law `prove_path` reads over the
/// posted moves: each step of `chain` (a ball centre and the pose the
/// tool holds there) keeps the ball radius, less the oracle's float
/// allowance, plus the drift of the pose between its ends off every
/// facet.
pub(super) fn prove(model: (&[Triangle], &[[f64; 6]]), r: f64, chain: &[(Point3, [f64; 3])]) -> Result<(), String> {
    for w in chain.windows(2) {
        let ((a, pa), (b, pb)) = (w[0], w[1]);
        let need = r - TOUCH + axis_drift(pa, pb, r);
        let got = seg_clearance(a, b, model.0, model.1, need + 1e-6);
        if got.is_nan() || got < need {
            return Err(format!(
                "its swept ball comes {:.4} mm from the part, inside the {r:.3} mm ball radius - it would gouge",
                got.max(0.0)
            ));
        }
    }
    Ok(())
}
