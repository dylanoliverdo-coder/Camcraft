//! #3397: a re-entry helix stands apart from each earlier helix that bores
//! at the same depth - the helix site search of the pass-start restart
//! (split out of `descent_dive.rs` at the 400-line seam) and the overlap
//! test it can apply. Two helices whose orbits overlap bore one column
//! twice; the second one is moved to a site of its own where one fits.
//! Provenance: this crate's own plane geometry (two circles meet where
//! their centres stand closer than the sum of their radii). No vendor
//! material consulted.

use crate::cl::{ArcPlane, Move, MoveKind, lattice};
use crate::entry::{disc_clears, dive_room};
use crate::geo2d::Point2;
use crate::links::helix_turns;

use super::descent::{Descent, Lvl, helix_parts};
use super::descent_dive::helix_clears_prior;
use super::descent_pass_room::{along_pass, links_to};
use super::levels::Motion;

/// Slack of the overlap test (mm): orbits that only touch are apart.
const APART_EPS: f64 = 1e-6;

/// Two depths are one level within this (mm): half the micron lattice
/// the path's points snap to, and more.
const SAME_DEPTH: f64 = 1e-3;

/// Does a helix of radius `r` about `center`, boring down to `z`, overlap
/// an earlier helix of `prior` that bored down to the same depth? An
/// earlier helix is read from its last arc: a descending XY arc feed that
/// ends at `z`; its orbit radius is the distance of its start from its
/// centre. The orbits overlap where the centres stand closer than the sum
/// of the radii.
#[must_use]
pub(super) fn overlaps_prior_helix(prior: &[Move], center: Point2, r: f64, z: f64) -> bool {
    prior.iter().filter(|m| m.kind == MoveKind::Feed).any(|m| {
        let Some(arc) = m.arc.as_ref().filter(|a| a.plane == ArcPlane::Xy) else { return false };
        let (z0, z1) = (m.from.z.min(m.to.z), m.from.z.max(m.to.z));
        if z1 - z0 <= APART_EPS || (z0 - z).abs() > SAME_DEPTH {
            return false;
        }
        let rp = (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y);
        let d = (center.x - arc.center.x).hypot(center.y - arc.center.y);
        d.is_finite() && rp.is_finite() && d < rp + r - APART_EPS
    })
}

/// Is the descent `d` no helix, or a helix that overlaps no earlier helix
/// of `prior` ([`overlaps_prior_helix`]) on its way down to `z`?
#[must_use]
pub(super) fn apart(prior: &[Move], d: &Descent, z: f64) -> bool {
    helix_parts(d).is_none_or(|(_, c, _, _, r)| !overlaps_prior_helix(prior, c, r, z))
}

/// The helix site search of a restart: each radius of the approach's
/// list, at the pass start and then along the pass, at eight centres
/// about each - in the level's certified room and crossing no prior cut.
/// With `must_link`, a site off the pass start must link to it at depth;
/// without, the room's own dive site is tried last. With `apart`, a site
/// whose helix overlaps an earlier helix (#3397) is skipped.
#[allow(clippy::too_many_arguments)]
pub(super) fn find_helix_site(
    prior: &[Move],
    l: &Lvl,
    from: f64,
    z: f64,
    zig: bool,
    m: &Motion,
    must_link: bool,
    apart: bool,
) -> Option<(Point2, Point2, f64, f64)> {
    let e = *l.pass.first()?;
    let a = &m.links.approach;
    let fits = |c: Point2, r: f64| !apart || !overlaps_prior_helix(prior, c, r, z);
    for r in a.helix_radii(m.helix_radius) {
        let pitch = if zig { m.links.helix_pitch } else { a.entry_pitch(r) };
        let Some(turns) = helix_turns(from - z, r, pitch) else { continue };
        for q in std::iter::once(e).chain(along_pass(l, m)) {
            if must_link && (q.x != e.x || q.y != e.y) && !links_to(l, q, e) {
                continue;
            }
            for k in 0..8 {
                let (sn, cs) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
                let c = Point2::new(lattice(q.x + r * cs), lattice(q.y + r * sn));
                if disc_clears(l.cen.room(), c, r + 1e-3) && fits(c, r) && helix_clears_prior(prior, l, q, c, from, z, turns, m) {
                    return Some((q, c, turns, r));
                }
            }
        }
        if !must_link && let Some(c) = dive_room(l.cen.room(), r + 1e-3) {
            let q = Point2::new(lattice(c.x - r), lattice(c.y));
            let center = Point2::new(lattice(q.x + r), lattice(q.y));
            if fits(center, r) && helix_clears_prior(prior, l, q, center, from, z, turns, m) {
                return Some((q, center, turns, r));
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "helix_apart_tests.rs"]
mod tests;
