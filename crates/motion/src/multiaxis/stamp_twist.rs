//! The swarf pose on a TWISTED ruling (#5793). On a developable flank
//! the tool lies on the ruling and its flank is tangent all along it.
//! On a ruled surface that is not developable the normal turns about
//! the ruling ([`super::twist`]), so a flank laid on the ruling at the
//! ball's contact stands `r(1 - cos phi)` in the surface farther along
//! it. The ball's own path is the plan's and cuts the flank at the
//! plan's tolerance under any pose about its centre; what the pose
//! must prove is that the FLANK above the ball is in air.
//!
//! So the pose starts on the ruling and is lifted off it, toward the
//! contact normal, by the smallest angle of a fixed ladder at which
//! the flank proof ([`column_clear`]) holds: the
//! lift moves the flank off the surface in proportion to the distance
//! along it, and the twist error grows with the square of that
//! distance, so a small lift clears a moderate twist. A station where
//! no lift of the ladder is proved refuses the path by name - a flank
//! is never posted in the part.
//!
//! A pose proved at a station says nothing of the poses the control
//! holds ON THE WAY to it ([`between`]). The ruling is read per facet
//! and the lift is a step of a ladder, so the pose jumps from station
//! to station: on the blade of the issue two poses 0.14 mm apart stood
//! 6 degrees apart (the read ruling of the next facet, and a lift of 3
//! degrees after one of 0.25), each proved, and the turn between them
//! stood the flank past the tolerance. And a cut entered out of air
//! comes down under its pose beside the blade for the whole plunge. So
//! the move into each cutting station of a twisted region is proved for
//! its whole length by the sweep of [`super::stamp_between`], on the tip
//! line and the great-circle turn the control runs. Where it is not,
//! the pose is lifted farther up the same ladder until the station and
//! the way to it are both proved; where no lift does it, the cut is
//! halved at the middle of the plan's own centre line and each half is
//! posed and proved as a station of its own. This only chooses among
//! proved poses and adds proved stations: the guard of the finished
//! path (`stamp_between::guard_between`) stays the judge of every move.
//!
//! Provenance: re-positioning a cylindrical cutter on a non-developable
//! ruled surface, off the pose that is tangent at one point, to remove
//! the interference is the subject of the published flank-milling
//! literature (Liu, "Five-axis NC cylindrical milling of sculptured
//! surfaces", Computer-Aided Design 27, 1995; Redonnet, Rubio, Dessein,
//! "Side milling of ruled surfaces: optimum positioning of the milling
//! cutter and calculation of interference", International Journal of
//! Advanced Manufacturing Technology 14, 1998). Refining a tool path
//! until the deviation between two programmed poses holds a tolerance
//! is the standard interpolation practice of multi-axis CL data. The
//! lift ladder and the halving rule are our own design notes, on this
//! codebase's own flank proofs. No vendor material consulted.

use crate::cl::{is_vertical, MoveKind};
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::retip::{along, UP};
use super::stamp::Station;
use super::stamp_between::{sweep_proved, Motion, Sweep};
use super::stamp_link::{contact_normal, flank_clear, ruled_sign, turn_deg, LINK_TURN_DEG, SIN_MIN};
use super::stamp_pose::{Mesh, Ruled};

/// The lifts tried, degrees off the ruling toward the contact normal,
/// smallest first. The last one is the widest pose still read as lying
/// with the blade (the ten-degree band of [`SIN_MIN`]).
pub(super) const LIFTS_DEG: [f64; 9] = [0.0, 0.25, 0.5, 1.0, 2.0, 3.0, 5.0, 7.5, 10.0];

/// The flank proof of a twisted pose: the whole column from the ball
/// centre `c` along `a` stands at least `r - tol` from every facet at
/// EVERY point, not only at samples - the dense proof of
/// [`flank_clear`] (`stamp_flank`, #6021), which halves a span until
/// the nearest-point bound holds the floor, and fails closed on a spent
/// budget, a NaN read or a non-unit axis.
pub(super) fn column_clear(c: Point3, a: [f64; 3], r: f64, tol: f64, mesh: &Mesh) -> bool {
    flank_clear(c, a, r, tol, mesh.facets, mesh.boxes, &mesh.bounds)
}

/// The flank proof of any pose a swarf station states: the ruled pose,
/// the hold, the lean law's fallback and the facet-plane ruling answer
/// to the same every-point column proof as the twisted pose
/// ([`column_clear`]), on a developable region and on a twisted one.
pub(super) fn pose_clear(c: Point3, a: [f64; 3], r: f64, rl: Ruled, mesh: &Mesh) -> bool {
    column_clear(c, a, r, rl.tol, mesh)
}

/// No half of a halved cut is shorter than this, mm: a cut under twice
/// it is left whole, and the guard of the finished path judges it.
pub(super) const PIECE_MIN: f64 = 0.25;

/// The move the post runs into the station `s` under the pose `a`. In
/// a cut the tip runs from the last tip while the pose turns from
/// `held`. Out of `air` the pose is swung first, at a standstill, and
/// the ball then comes down the plan's own centre line under it (the
/// stamp re-centres the tip in air on a twisted region).
fn way(s: &Station, r: f64, air: bool, held: [f64; 3], a: [f64; 3]) -> Motion {
    let a0 = if air { a } else { held };
    Motion { tip0: along(s.from, a0, -r), a0, tip1: along(s.to, a, -r), a1: a }
}

/// The pose of the station `s` of a twisted region with the WAY to it
/// proved (module header): the pose it holds, and the two halves it is
/// cut into instead where no pose is proved for the whole move. `kind`
/// is the kind the station posts as, `air` whether the machine is in
/// air entering it, `held` the pose coming in, `pose` the pose the law
/// stated (its column proved at the station, [`pose_clear`]).
///
/// The stated pose stands where there is nothing to prove or to gain:
/// on a developable region, on a rapid (not a cut: the tolerance does
/// not bound it), where the move is upright end to end, where the turn
/// is the link law's (past [`LINK_TURN_DEG`], taken through air), and
/// where the sweep of the move is proved. Else the pose is lifted off
/// the tangent plane toward the contact normal by the first later step
/// of [`LIFTS_DEG`] whose column and whose way are both proved. Else a
/// cut at least two [`PIECE_MIN`] long is halved at the middle of the
/// plan's centre line, so the ball keeps the plan's path. Else the
/// stated pose stands, and the guard of the finished path judges it.
#[allow(clippy::too_many_arguments)] // one station's flat read
pub(super) fn between(
    s: &Station,
    mesh: &Mesh,
    r: f64,
    rl: Ruled,
    kind: MoveKind,
    air: bool,
    held: [f64; 3],
    pose: Option<[f64; 3]>,
) -> (Option<[f64; 3]>, Option<[Station; 2]>) {
    let a1 = pose.unwrap_or(UP);
    if rl.twist.is_empty() || kind == MoveKind::Rapid || (is_vertical(&a1) && (air || is_vertical(&held))) {
        return (pose, None);
    }
    let turns = |a: [f64; 3]| !air && turn_deg(held, a) > LINK_TURN_DEG;
    let proved = |a: [f64; 3]| sweep_proved(way(s, r, air, held, a), r, rl.tol, mesh.facets, mesh.boxes, &mesh.bounds) == Sweep::Clear;
    if turns(a1) || proved(a1) {
        return (pose, None);
    }
    // The stated pose, split into its part in the tangent plane and
    // its lift off it; a pose that stands with the normal has no lift
    // to add (every step of the ladder is under it), and an upright one
    // is the answer to air or a floor, not a flank's to lift.
    let (n, d) = contact_normal(s.to, mesh.facets, mesh.boxes);
    let sn0 = a1[0] * n[0] + a1[1] * n[1] + a1[2] * n[2];
    let e = [a1[0] - sn0 * n[0], a1[1] - sn0 * n[1], a1[2] - sn0 * n[2]];
    let l = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
    if !is_vertical(&a1) && d.is_finite() && l.is_finite() && l > SIN_MIN {
        for deg in LIFTS_DEG {
            let (sn, cs) = deg.to_radians().sin_cos();
            if sn <= sn0 + 1e-9 {
                continue;
            }
            let a = [cs * e[0] / l + sn * n[0], cs * e[1] / l + sn * n[1], cs * e[2] / l + sn * n[2]];
            if a[2] >= -1e-9 && !turns(a) && column_clear(s.to, a, r, rl.tol, mesh) && proved(a) {
                return (Some(a), None);
            }
        }
    }
    let t = s.to - s.from;
    let len = t.dot(t).max(0.0).sqrt();
    if air || !(len.is_finite() && len >= 2.0 * PIECE_MIN) {
        return (pose, None);
    }
    let mid = Point3::new((s.from.x + s.to.x) * 0.5, (s.from.y + s.to.y) * 0.5, (s.from.z + s.to.z) * 0.5);
    let piece = |from, to| Station { kind: s.kind, feed: s.feed, from, to, mv: s.mv };
    (pose, Some([piece(s.from, mid), piece(mid, s.to)]))
}

/// A ruling this far off level is signed by its own slope (up, never
/// down); a level one has no slope to read and takes the continuity
/// rule of the developable pose ([`ruled_sign`]).
const LEVEL_Z: f64 = 1e-3;

/// The pose of one station whose contact facet holds a twisted ruling
/// `d` (unit), with contact normal `n`. `Ok(None)` when the contact is
/// not on the flank (an edge under the ball, or the ruling seen head
/// on): the lean law and its fallback speak for it, as they do for the
/// developable pose. `Err` when the flank is proved in air at no lift.
#[allow(clippy::too_many_arguments)] // one station's flat read
pub(super) fn pose(
    s: &Station,
    mesh: &Mesh,
    r: f64,
    rl: Ruled,
    n: Point3,
    d: [f64; 3],
    held: [f64; 3],
    last_lean: Option<[f64; 3]>,
) -> Result<Option<[f64; 3]>, GenError> {
    let d = Point3::new(d[0], d[1], d[2]);
    let dn = d.dot(n);
    let d3 = Point3::new(d.x - n.x * dn, d.y - n.y * dn, d.z - n.z * dn);
    let l = d3.dot(d3).sqrt();
    if !(l.is_finite() && l > SIN_MIN && dn.abs() <= SIN_MIN) {
        return Ok(None);
    }
    let t = Point3::new(d3.x / l, d3.y / l, d3.z / l);
    let a0 = if t.z > LEVEL_Z {
        [t.x, t.y, t.z]
    } else if t.z < -LEVEL_Z {
        [-t.x, -t.y, -t.z]
    } else {
        ruled_sign(t, held, last_lean)
    };
    for deg in LIFTS_DEG {
        let (sn, cs) = deg.to_radians().sin_cos();
        let a = [cs * a0[0] + sn * n.x, cs * a0[1] + sn * n.y, cs * a0[2] + sn * n.z];
        if a[2] >= -1e-9 && column_clear(s.to, a, r, rl.tol, mesh) {
            return Ok(Some(a));
        }
    }
    Err(GenError::Invalid(format!(
        "swarf pose at move {} (ball centre {:.2}, {:.2}, {:.2}): the ruling [{:.3} {:.3} {:.3}] \
         is twisted, and a flank on it stands in the part at every lift up to {:.0} deg off it \
         (tolerance {:.3} mm) - refused: the twist error of this flank is past the tolerance; \
         loosen the tolerance or finish it with 5-Axis Parallel or Scallop",
        s.mv,
        s.to.x,
        s.to.y,
        s.to.z,
        a0[0],
        a0[1],
        a0[2],
        LIFTS_DEG[LIFTS_DEG.len() - 1],
        rl.tol
    )))
}
