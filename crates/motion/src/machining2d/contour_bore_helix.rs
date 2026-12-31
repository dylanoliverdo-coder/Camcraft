//! The bore side's helix placement and earlier-band orbit crossing
//! check (split out of `contour_bore.rs` at the 400-line seam, #8810).
//!
//! Provenance: standard helical entry interpolation per public G-code
//! manuals and machining handbooks; the legality is the pocket ladders'
//! own (`entry::disc_clears`, `entry::dive_room`). No vendor material
//! consulted.

use crate::cl::{Move, MoveKind, PathBuilder, lattice};
use crate::entry::{disc_clears, dive_room, helix_closed};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::helix_turns;

use super::arc_cross::seg_crosses_prior;
use super::arcs::ARC_FIT_TOL;
use super::contour_bore::{BoreStep, dist};
use super::contour_entry::Engage;
use super::contour_new_column::{Orbit, helix_with_link};
use super::descent::Lvl;

/// The bore side's helix from `from` (M11.3): the orbit placed to close
/// ON the lead-in's start where a center a radius off it has the room, else
/// on the first cut a little along it, else on an earlier band's orbit that
/// still fits (#7158), else the floor's widest room with a link; radii down
/// to the minimum. A site that crosses a feed of an earlier band is passed
/// over ([`orbit_crosses`]). `None` (nothing posted) where none fits.
///
/// The site never depends on the level's own Z: a lower level starts at the
/// plane above (`BoreStep::opened`), which is open only under the orbit that
/// the level above flew. So each level of a band must take the same site.
#[allow(clippy::too_many_arguments)]
pub(super) fn helix_onto(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lvl: &Lvl,
    along: &[Point2],
    pitch_of: &dyn Fn(f64) -> f64,
    leg: Point2,
    from: f64,
) -> Option<(Point2, Option<Point2>)> {
    let Engage { p, center, prior, .. } = *eng;
    let a = &p.links.approach;
    let BoreStep { e2, z, tz, .. } = *s;
    for r in a.helix_radii(p.helix_radius) {
        let Some(t) = helix_turns(from - z, r, pitch_of(r)) else {
            continue;
        };
        let at_e = std::iter::once(e2).chain(along.iter().copied()).flat_map(|q| {
            (0..8).filter_map(move |k| {
                let (sn, cs) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
                let c = Point2::new(lattice(q.x + r * cs), lattice(q.y + r * sn));
                disc_clears(center, c, r + 1e-3).then_some((q, c))
            })
        });
        // #7158: an earlier band's own orbit, where it still fits: the
        // same circle descends through the column that band cleared.
        let earlier = earlier_orbits(prior, r).into_iter().filter(|&(_, c)| disc_clears(center, c, r + 1e-3));
        let room = std::iter::once_with(|| {
            dive_room(center, r + 1e-3).map(|c| {
                let d = Point2::new(c.x - r, c.y);
                (d, Point2::new(lattice(d.x + r), lattice(d.y)))
            })
        })
        .flatten();
        // The first site whose helix crosses no feed of an earlier band;
        // where every site does, the first one (the verifier names it).
        // Judged over the band's full depth, so each level answers the same.
        let top = (p.entry_top() + a.plunge_height.max(0.0)).min(p.clearance_z);
        let crosses = |&(d, c): &(Point2, Point2)| orbit_crosses(d, c, top, p.bottom_z, prior);
        let mut sites = at_e.chain(earlier).chain(room).peekable();
        let first = sites.peek().copied();
        let placed = if prior.is_empty() { first } else { sites.find(|s| !crosses(s)).or(first) };
        if let Some((d, c)) = placed {
            // #9163: turns are a whole number, so the real drop of one turn is
            // not the same on each level. Over the floor of a turn that drops
            // `up`, the last turn of a helix that drops `own` cuts up to
            // `stepdown + up - own`, and never more than `own` (its first turn
            // cuts no deeper). That is over one stepdown only where
            // `up > own > stepdown`; a turn of one stepdown is safe there.
            let own = (from - z) / t;
            let steep = own > p.stepdown + 1e-6 && floor_drop(b.moves(), prior, d, c, z).is_some_and(|up| up > own + 1e-6);
            let pitch = if steep { p.stepdown } else { pitch_of(r) };
            let Some(turns) = (if steep { helix_turns(from - z, r, pitch) } else { Some(t) }) else {
                continue;
            };
            if leg.x != d.x || leg.y != d.y {
                b.push(MoveKind::Rapid, Point3::new(d.x, d.y, tz), None);
            }
            if r < p.helix_radius {
                b.note_once(&format!("entry: the helix fits only under its radius - flown at {r:.3} mm, within the minimum radius"));
            }
            b.push(MoveKind::Rapid, Point3::new(d.x, d.y, from), None);
            return Some((d, helix_with_link(b, eng, s, lvl, &Orbit { start: d, center: c, from, turns, pitch })));
        }
    }
    None
}

/// The drop of one turn of the last helix that landed over `z` on the orbit
/// about `c` through `d` (#9163): the slope of the floor that the next helix
/// on this orbit meets. `None` where no level above flew the orbit.
pub(super) fn floor_drop(done: &[Move], prior: &[Move], d: Point2, c: Point2, z: f64) -> Option<f64> {
    let lands = |m: &&Move| {
        m.kind == MoveKind::Feed
            && m.to.z < m.from.z
            && m.to.z > z
            && dist(Point2::new(m.to.x, m.to.y), d) <= 1e-6
            && m.arc.as_ref().is_some_and(|a| dist(Point2::new(a.center.x, a.center.y), c) <= 1e-6)
    };
    let last = done.iter().chain(prior).filter(lands).min_by(|a, b| a.to.z.total_cmp(&b.to.z))?;
    // A turn is two arcs of one drop (`entry::helix_closed`).
    Some(2.0 * (last.from.z - last.to.z))
}

/// Does the circle about `c` through `d` cross a feed of `prior` at any
/// depth from `top` down to `bottom` (#7158)? Each chord is held over the
/// whole range, not over the turn that cuts it: the answer is the same for
/// each level of the band, and it never misses a crossing of one of them.
fn orbit_crosses(d: Point2, c: Point2, top: f64, bottom: f64, prior: &[Move]) -> bool {
    let mut orbit = PathBuilder::new(Point3::new(d.x, d.y, top));
    helix_closed(&mut orbit, d, c, top, bottom, 1.0, 1.0, true);
    orbit.moves().iter().flat_map(|m| m.chords(ARC_FIT_TOL)).any(|(a0, a1)| seg_crosses_prior(a0, a1, top, bottom, prior))
}

/// The helix orbits of `prior` of radius `r` (#7158): `(start, center)`
/// of each descending arc, in move order, each start once. An orbit
/// flown again on its own circle and in its own sense crosses none of it.
fn earlier_orbits(prior: &[Move], r: f64) -> Vec<(Point2, Point2)> {
    let mut out: Vec<(Point2, Point2)> = Vec::new();
    for mv in prior {
        let Some(arc) = mv.arc.as_ref().filter(|_| mv.kind == MoveKind::Feed && mv.to.z < mv.from.z) else {
            continue;
        };
        let (d, c) = (Point2::new(mv.from.x, mv.from.y), Point2::new(arc.center.x, arc.center.y));
        if (dist(d, c) - r).abs() <= 1e-6 && !out.iter().any(|&(e, f)| e == d && f == c) {
            out.push((d, c));
        }
    }
    out
}
