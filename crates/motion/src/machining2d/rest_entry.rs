//! Cleared-space entry for a 2D rest pass (#2032).
//!
//! The plunge stands only where the whole cutter disc, with a margin,
//! is proved clear of the stock the previous cut left, and the feed
//! from that point into the rest stays inside the legal cutter-center
//! area. A clear tool axis is not a proof. Unknown stock stays
//! occupied. Where no such route exists the entry is refused by name;
//! an entry hole is never assumed.
//!
//! Provenance: clearance of a disc against a region is the region grown
//! by the disc's radius (Minkowski sum; M. Held, "On the Computational
//! Geometry of Pocket Machining", LNCS 500, Springer 1991). What a
//! larger cutter leaves a smaller one is the opening in Z. Yao, S. K.
//! Gupta and D. S. Nau, "Algorithms for selecting cutters in multi-part
//! milling problems", Computer-Aided Design 35(9), 2003. The margin and
//! every refusal are this project's decision. No other CAM product's
//! code or output was consulted.

use crate::geo2d::{Point2, Region};

use super::face::GenError;
use super::rest2d::{REST_MARGIN, REST_REACH, RestEntry, RestPlan};
use super::ring::on_boundary;
use super::{adaptive::RestStock, chord_clear};

/// No proved route from cleared space into the rest.
pub(super) const REST_ENTRY_NONE: &str = "no proved cleared-space entry: the full cutter has no route through stock the previous cut left clear, and no entry hole is assumed";

/// No stock was given for the entry proof.
pub(super) const REST_ENTRY_MISSING: &str = "rest entry needs the stock the previous operations leave: none was given (missing stock), unknown stock stays occupied, and no entry hole is assumed";

/// The stock cannot be read, so it cannot prove an entry.
pub(super) const REST_ENTRY_STALE: &str = "rest entry will not use this stock: it is stale or unreadable, unknown stock stays occupied, and no entry hole is assumed";

/// The entry guards, each on in every build. The unit tests switch one
/// off at a time (#2032: remove each footprint, depth, and stock-validity
/// guard separately).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Guards {
    /// The whole disc must be clear, not only the tool axis.
    pub footprint: bool,
    /// Every depth of the descent is read, not only the first.
    pub depth: bool,
    /// Missing, stale, and unknown stock stay occupied.
    pub stock: bool,
}

impl Guards {
    pub(super) const ALL: Guards = Guards {
        footprint: true,
        depth: true,
        stock: true,
    };
}

/// Named refusal for a cut depth no proved floor reaches.
pub(super) fn unsupported_depth(z: f64, proved_to: f64) -> String {
    format!(
        "rest entry is not proved at Z{z:.3}: the stock is proved down to Z{proved_to:.3} only, and an unproved depth stays occupied"
    )
}

/// Named refusal for a rest pass that has no proved route from cleared
/// space and does not start in it.
pub(super) fn unseated(at: Point2) -> String {
    format!(
        "{REST_ENTRY_NONE}: the rest pass at X{:.3} Y{:.3} has no straight feed from proved clear stock, and its own start is not proved clear",
        at.x, at.y
    )
}

/// Stock floors the entry reads. A depth with no floor is recorded, not
/// guessed: the depth guard refuses it.
pub(super) fn from_stock(
    stock: &RestStock,
    scope: &Region,
    levels: &[f64],
) -> Result<RestEntry, GenError> {
    let mut occupied = Vec::with_capacity(levels.len());
    let mut known = Vec::with_capacity(levels.len());
    let mut unsupported = None;
    let proved_to = stock.deepest();
    for &z in levels {
        let speaking: Vec<_> = stock.floors().iter().filter(|f| f.z <= z + 1e-9).collect();
        if speaking.is_empty() {
            unsupported = Some((z, proved_to));
            occupied.push(scope.clone());
            known.push(scope.clone());
            continue;
        }
        let mut occ: Option<Region> = None;
        let mut kn: Option<Region> = None;
        for f in speaking {
            let both = f.remaining.union(&f.uncertain)?;
            occ = Some(match &occ {
                Some(b) => b.intersect(&both)?,
                None => both,
            });
            kn = Some(match &kn {
                Some(b) => b.intersect(&f.remaining)?,
                None => f.remaining.clone(),
            });
        }
        occupied.push(occ.unwrap_or_else(Region::empty));
        known.push(kn.unwrap_or_else(Region::empty));
    }
    Ok(RestEntry {
        scope: scope.clone(),
        occupied,
        known,
        missing: false,
        stale: false,
        unsupported,
    })
}

/// Missing, stale, and unproved depth, before any plunge is placed.
pub(super) fn refuse_stock(entry: &RestEntry, g: Guards) -> Result<(), GenError> {
    if g.stock && entry.missing {
        return Err(GenError::Invalid(REST_ENTRY_MISSING.into()));
    }
    if g.stock && entry.stale {
        return Err(GenError::Invalid(REST_ENTRY_STALE.into()));
    }
    if g.depth
        && let Some((z, to)) = entry.unsupported
    {
        return Err(GenError::Invalid(unsupported_depth(z, to)));
    }
    Ok(())
}

/// Prepend one proved plunge to each pass that does not already start
/// in cleared space. A closed pass rotates its seam to a vertex the
/// plunge can reach without the feed crossing that pass or leaving the
/// rest's reach. An open pass whose start no such feed reaches is fed at
/// a later vertex, walks back to its start and then runs as planned. A
/// pass with no such feed is refused by name; its own dive is never kept.
pub(super) fn seat_passes(
    passes: &mut [Vec<Point2>],
    plan: &RestPlan,
    r: f64,
    g: Guards,
) -> Result<(), GenError> {
    refuse_stock(&plan.entry, g)?;
    let room = entry_room(plan, r, g)?;
    let spots = boundary_spots(&room);
    if spots.is_empty() {
        return Err(GenError::Invalid(REST_ENTRY_NONE.into()));
    }
    // Inside this growth the approach is not a cleared-floor lap (#1816).
    let zone = plan.rest.offset(r + REST_REACH * 0.5)?;
    let mut seats = Vec::with_capacity(passes.len());
    for (i, pass) in passes.iter().enumerate() {
        if pass.len() < 2 || in_region(&room, pass[0]) {
            seats.push(None);
            continue;
        }
        let seat = best_seat(pass, &spots, &plan.own_center, &zone, passes, i);
        // A pass whose own start is not proved clear and that has no proved
        // feed from cleared space would dive into stock with no proof: the
        // requested entry is refused by name, never kept (#2032).
        if g.footprint && seat.is_none() {
            return Err(GenError::Invalid(unseated(pass[0])));
        }
        seats.push(seat);
    }
    for (pass, seat) in passes.iter_mut().zip(seats) {
        let Some((idx, at)) = seat else { continue };
        if idx > 0 && closed_pass(pass) {
            let n = pass.len() - 1;
            let mut rotated = Vec::with_capacity(n + 2);
            rotated.extend_from_slice(&pass[idx..n]);
            rotated.extend_from_slice(&pass[..=idx]);
            *pass = rotated;
        } else if idx > 0 {
            // Out to the start and back over the same segments: no new
            // crossing, and the whole row is still cut.
            let mut walked: Vec<Point2> = pass[..=idx].iter().rev().copied().collect();
            walked.extend_from_slice(&pass[1..]);
            *pass = walked;
        }
        // A hair outside the rest's reach is a cleared-floor lap (#1816).
        // The plunge then stays on the pass, but only where the pass start
        // is itself proved clear. A real approach still leads.
        let lead = dist(at, pass[0]);
        if lead > 1e-4 && (lead >= 0.05 || zone.contains(at) || !in_region(&room, pass[0])) {
            pass.insert(0, at);
        }
    }
    Ok(())
}

fn entry_room(plan: &RestPlan, r: f64, g: Guards) -> Result<Region, GenError> {
    let layers = if g.stock {
        &plan.entry.occupied
    } else {
        &plan.entry.known
    };
    let chosen = if g.depth || layers.len() <= 1 {
        layers.as_slice()
    } else {
        &layers[..1]
    };
    let mut material = Region::empty();
    for layer in chosen {
        material = material.union(layer)?;
    }
    // Clear stock, read small: the scope less every occupied layer.
    let clear = if plan.entry.scope.is_empty() {
        Region::empty()
    } else {
        plan.entry.scope.difference(&material)?
    };
    // The whole disc, plus the rest margin, must lie in that clear
    // stock. Without the footprint guard the axis is trusted.
    let inset = if g.footprint { r + REST_MARGIN } else { 0.0 };
    let inner = if inset > 1e-9 { clear.offset(-inset)? } else { clear };
    // The approach stays in the legal centers. Eroding them by the dive's
    // wall margin would push the plunge onto cleared floor the rest rings
    // are not allowed to lap (#1816); the dive certificate is widened
    // instead, so a point on this boundary is still accepted.
    let room = if plan.own_center.is_empty() { Region::empty() } else { inner.intersect(&plan.own_center)? };
    if room.is_empty() {
        return Err(GenError::Invalid(REST_ENTRY_NONE.into()));
    }
    Ok(room)
}

fn boundary_spots(room: &Region) -> Vec<Point2> {
    let mut spots = Vec::new();
    for looped in room.loops() {
        spots.extend(densify(looped.points(), 0.5));
    }
    spots
}

fn closed_pass(pass: &[Point2]) -> bool {
    pass.len() >= 3 && dist(pass[0], pass[pass.len() - 1]) <= 1e-4
}

/// Cleared spot and the pass vertex it may feed to. The chord stays in
/// the legal centers and cuts no pass. A feed that stays in the rest's
/// reach (`zone`) wins over a shorter one across cleared floor (#1816).
fn best_seat(
    pass: &[Point2],
    spots: &[Point2],
    legal: &Region,
    zone: &Region,
    passes: &[Vec<Point2>],
    self_i: usize,
) -> Option<(usize, Point2)> {
    let near: Vec<Point2> = spots.iter().copied().filter(|&q| in_region(zone, q)).collect();
    let seat = Seat { pass, legal, passes, self_i };
    seat.among(&near, Some(zone)).or_else(|| seat.among(spots, None))
}

struct Seat<'a> {
    pass: &'a [Point2],
    legal: &'a Region,
    passes: &'a [Vec<Point2>],
    self_i: usize,
}

impl Seat<'_> {
    /// Cheapest proved feed from `spots`. A closed ring can start at any
    /// vertex. An open row fed at vertex k walks back to its start, so k
    /// costs twice the row up to it.
    fn among(&self, spots: &[Point2], zone: Option<&Region>) -> Option<(usize, Point2)> {
        let pass = self.pass;
        let closed = closed_pass(pass);
        let (pts, n_vert) = if closed { (&pass[..pass.len() - 1], pass.len() - 1) } else { (pass, pass.len()) };
        let mut best: Option<(f64, usize, Point2)> = None;
        let mut walked = 0.0;
        for (idx, &v) in pass.iter().enumerate().take(n_vert) {
            if idx > 0 && !closed {
                walked += 2.0 * dist(pass[idx - 1], v);
            }
            if best.as_ref().is_some_and(|(bc, _, _)| walked >= *bc) {
                break;
            }
            if zone.is_some_and(|z| !in_region(z, v)) {
                continue;
            }
            let mut nearest: Option<(f64, Point2)> = None;
            for &q in spots {
                let d = dist(q, v);
                if nearest.as_ref().is_some_and(|(bd, _)| d >= *bd) || best.as_ref().is_some_and(|(bc, _, _)| d + walked >= *bc) {
                    continue;
                }
                // A ring's approach, or a row's fed past its start, can cut a
                // neighbouring pass. A row fed at its start is the entry.
                if super::waterscan::chord_crosses_path(q, v, pts, closed)
                    || !chord_ok(self.legal, q, v)
                    || ((closed || idx > 0) && crosses_others(q, v, self.passes, self.self_i))
                    || zone.is_some_and(|z| !chord_in(z, q, v))
                {
                    continue;
                }
                nearest = Some((d, q));
            }
            if let Some((d, q)) = nearest
                && best.as_ref().is_none_or(|(bc, _, _)| d + walked < *bc)
            {
                best = Some((d + walked, idx, q));
            }
        }
        best.map(|(_, idx, q)| (idx, q))
    }
}

/// The chord, sampled every 0.05 mm, stays in `zone`.
fn chord_in(zone: &Region, a: Point2, b: Point2) -> bool {
    let k = ((dist(a, b) / 0.05).ceil() as usize).clamp(1, 4096);
    (0..=k).all(|j| {
        let t = j as f64 / k as f64;
        in_region(zone, Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t))
    })
}

fn crosses_others(q: Point2, v: Point2, passes: &[Vec<Point2>], self_i: usize) -> bool {
    passes.iter().enumerate().any(|(i, p)| {
        if i == self_i {
            return false;
        }
        let closed = closed_pass(p);
        let pts = if closed { &p[..p.len() - 1] } else { p.as_slice() };
        super::waterscan::chord_crosses_path(q, v, pts, closed)
    })
}

fn chord_ok(legal: &Region, a: Point2, b: Point2) -> bool {
    chord_clear::chord_clears(legal, a, b) || chord_clear::chord_clears_on_lattice(legal, a, b)
}

fn in_region(region: &Region, p: Point2) -> bool {
    region.contains(p) || on_boundary(region, p)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

fn densify(pts: &[Point2], max: f64) -> Vec<Point2> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n.saturating_mul(2));
    if n == 0 {
        return out;
    }
    out.push(pts[0]);
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let k = ((dist(a, b) / max.max(1e-6)).ceil() as usize).clamp(1, 4096);
        for j in 1..=k {
            let t = j as f64 / k as f64;
            out.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/rest_entry.rs"]
mod tests;
