//! The Rotary Flow side chains' closure account and pose-safe walk
//! (#6076): whether each grouped side winds a whole number of turns
//! about the axis - the full wrap's claim, refused by name when it
//! does not - and the side walked at the azimuth step the swept-ball
//! guard can prove. Both read only domain values (world points and
//! an `Axis`), so they stand in the kernel next to the turns read
//! they rest on (`rotary_flow_pair::side_turns`); the app groups the
//! picks into sides and names them (`operation::side_chains`).
//! Moved verbatim from the app (the round-4 review: AGENTS.md "`app`
//! holds the document"); the only change is the side name, which the
//! caller now hands in (the panel's own naming stays the app's).
//!
//! Provenance: our own design notes
//! (`docs/decisions/6076-side-chains.md`); the chord-sag step is the
//! circle sagitta `r(1 - cos(θ/2))` the swept-ball guard already
//! charges (`rotary_flow_guard`). No vendor material consulted.

use super::axis::Axis;
use super::rotary_flow_pair::side_turns;
use crate::geometry::Point3;

/// One full turn, in radians: the azimuth step's period.
const TAU: f64 = std::f64::consts::TAU;

/// How far from a whole turn a side's winding may sit and still
/// close (#6076, turns). The closure is the ANGULAR EXTENT, never the
/// endpoints: a closed ring's unwrapped extent is exact to the vertex
/// dust, a helical edge that runs one pitch is exact to the mesh
/// tessellation's float, and an open loop leaves the one facet step
/// its own closing edge would span. A twentieth of a turn (18 deg) is
/// far above every one of those and far below any partial arc a pick
/// could mean - the smallest partial that matters is a quarter turn.
const CLOSURE_TOL_TURNS: f64 = 0.05;

/// The closure account of the grouped sides (#6076, the maintainer's
/// second decision): each side is measured by its ANGULAR EXTENT
/// about `ax` - the unwrap's own turns law, the same read the band
/// cut walks ([`side_turns`]). A side that winds a whole number of
/// turns closes and the band covers the full wrap; a side that does
/// not - the partial arc - refuses the full wrap BY NAME (`side`
/// names side `si`), and the operation falls back to the lap band
/// between the sides as picked, the note naming the fallback. The
/// sign is the winding's sense only: a side wound the other way
/// reads -1.0 and closes the same. A side the read cannot measure
/// (an off-model or on-axis pick) is left to the kernel's own
/// refusals, which name it at its own vertex.
pub fn closure_notes(
    chains: &[Vec<Point3>],
    ax: &Axis,
    side: impl Fn(usize) -> String,
) -> Vec<String> {
    let mut out = Vec::new();
    for (si, ch) in chains.iter().enumerate() {
        let Some(t) = side_turns(ch, ax) else {
            continue;
        };
        let n = t.round();
        if n != 0.0 && (t - n).abs() <= CLOSURE_TOL_TURNS {
            continue;
        }
        let side = side(si);
        out.push(format!(
            "Rotary Flow: {side} winds {t:.2} turns about the axis - not a whole number of \
             turns, so it does not close for the full wrap; the band falls back to the lap \
             band between the sides as picked"
        ));
    }
    out
}

/// The azimuth step a side chain is walked at (#6076). The flow
/// pass's pose is the radial about the axis, so one emitted move's
/// pose swing is the azimuth span it covers, and the swept-ball guard
/// charges that swing (`r·(1-cos(θ/2))`, rotary_flow_guard) against
/// the push-out's chord budget. A move kept within this step charges
/// at most half the budget - the step is `2·acos(1 - tol/(2r))` over
/// the flow pass's own chord tolerance (`ARC_FIT_TOL`, the same
/// number the kernel chords the band with). The shipped fixtures'
/// lattices run coarser than this and pass the guard; the step bites
/// only the sparse chains a CAD import leaves, a straight wall's two
/// endpoints above all, whose one move would swing a whole flank.
fn azimuth_step(r: f64) -> f64 {
    let tol = crate::machining2d::ARC_FIT_TOL;
    if !(r.is_finite() && r > 0.0) {
        return 0.0;
    }
    2.0 * (1.0 - tol / (2.0 * r)).clamp(-1.0, 1.0).acos()
}

/// The side chains walked at the pose-safe azimuth step: between two
/// consecutive points that wind farther apart than the step, the
/// straight run between them is filled with the points at the step.
/// Every consecutive pair of a side chain is a mesh edge of the pick
/// (the feature walk and the joins both ride edges), so the inserts
/// stand on the model the guard proves against. A chain whose points
/// already wind inside the step comes out byte for byte the same.
pub fn densify_sides(chains: &mut [Vec<Point3>], ax: &Axis, r: f64) {
    let step = azimuth_step(r);
    if !(step.is_finite() && step > 1e-9) {
        return;
    }
    // Any right-handed pair about the axis serves: the step counts on
    // azimuth DIFFERENCES, and a difference is invariant under a
    // rotation of the basis about the axis.
    let any = if ax.dir.z.abs() < 0.9 {
        Point3::new(0.0, 0.0, 1.0)
    } else {
        Point3::new(1.0, 0.0, 0.0)
    };
    let c = ax.dir.cross(any);
    let len = c.dot(c).sqrt();
    if !(len.is_finite() && len > 1e-12) {
        return;
    }
    let e1 = Point3::new(c.x / len, c.y / len, c.z / len);
    let e2 = ax.dir.cross(e1);
    let az = |q: &Point3| -> Option<f64> {
        let d = *q - ax.origin;
        let s = d.dot(ax.dir);
        let w = d - Point3::new(ax.dir.x * s, ax.dir.y * s, ax.dir.z * s);
        let rr = w.dot(w);
        (rr > 1e-24).then(|| w.dot(e2).atan2(w.dot(e1)))
    };
    for ch in chains.iter_mut() {
        if ch.len() < 2 {
            continue;
        }
        let mut out: Vec<Point3> = Vec::with_capacity(ch.len() * 2);
        for w in ch.windows(2) {
            let (a, b) = (w[0], w[1]);
            out.push(a);
            // The run's own unwound azimuth span (a segment longer
            // than half a turn is not a lattice read; it is left as
            // it stands, the kernel's own laws own it).
            let (Some(t0), Some(t1)) = (az(&a), az(&b)) else {
                continue;
            };
            let t1u = t1 + TAU * ((t0 - t1) / TAU).round();
            let span = (t1u - t0).abs();
            if !span.is_finite() || span <= step {
                continue;
            }
            let n = (span / step).ceil() as usize;
            for i in 1..n {
                let f = i as f64 / n as f64;
                out.push(Point3::new(
                    a.x + (b.x - a.x) * f,
                    a.y + (b.y - a.y) * f,
                    a.z + (b.z - a.z) * f,
                ));
            }
        }
        out.push(ch[ch.len() - 1]);
        *ch = out;
    }
}

#[cfg(test)]
#[path = "rotary_flow_closure_tests.rs"]
mod tests;
