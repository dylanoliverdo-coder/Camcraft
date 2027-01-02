//! Which contours have the fill of skipped HATCHes round them (#10168).
//!
//! A boundary can go round a hole and not hold it: one path with a slit to the hole, two fills that
//! meet on a line through it, or a row of tiles. The hole then stands in no path. So this reading
//! takes all the paths together and looks out from the middle of the contour. A window can be drawn
//! by such fills only, too: a contour that reads as a hole of the plate is then an island in it.
//!
//! Provenance: our own design. A convex shape that does not hold a point is seen from it in less
//! than half a turn (elementary plane geometry), so one plain fill beside a contour is never round it.
//!
//! Contract. It errs to the question: fills on two sides of a contour that together fill half of the
//! directions are round it. For a contour that reads as a hole, only a fill that starts away from it,
//! and where nothing is drawn, counts: the fill of a drawn plate starts at the hole.

use super::ring::{Ring, Work};
use super::{HatchDoubt, HatchFault, apart};
use crate::geo2d::Point2;
use crate::sketch_chains::{ChainId, ClosedChain, LoopRole, Nesting};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// The directions in which a contour looks for a fill. Half of them, or more, is round it.
const RAYS: u32 = 90;

/// A boundary path that no chain draws, with the index of its hatch.
pub(super) struct Undrawn {
    pub hatch: usize,
    pub ring: Ring,
}

fn nesting(chain: &ClosedChain) -> Option<&Nesting> {
    chain.nesting.as_ref().ok()
}

/// Give a doubt to each chain that the fills of `paths` go round, and to each chain in it.
pub(super) fn doubts(paths: &[Undrawn], chains: &[(&ClosedChain, Ring)], join: f64, work: &mut Work, out: &mut BTreeMap<ChainId, HatchDoubt>) -> Option<()> {
    let mut found: BTreeMap<ChainId, HatchDoubt> = BTreeMap::new();
    for (chain, ring) in chains {
        let Some(place) = nesting(chain) else { continue };
        if let Some(doubt) = round(paths, chains, (chain.id, place, ring), join, work)? {
            found.insert(chain.id, doubt);
        }
    }
    if found.is_empty() {
        return Some(());
    }
    // An outline that is not known changes the role of each chain in it, on each level.
    let parents: BTreeMap<ChainId, Option<ChainId>> = chains.iter().map(|(c, _)| (c.id, nesting(c).and_then(|n| n.parent))).collect();
    for (chain, _) in chains {
        let mut at = Some(chain.id);
        while let Some(id) = at {
            work.spend(1, 1)?;
            if let Some(doubt) = found.get(&id) {
                out.entry(chain.id).or_insert(*doubt);
                break;
            }
            at = parents.get(&id).copied().flatten();
        }
    }
    Some(())
}

/// The doubt of the chain `id` with the course `ring`, when fills go round it.
fn round(
    paths: &[Undrawn],
    chains: &[(&ClosedChain, Ring)],
    (id, place, ring): (ChainId, &Nesting, &Ring),
    join: f64,
    work: &mut Work,
) -> Option<Option<HatchDoubt>> {
    work.spend(ring.size(), 7)?;
    let from = ring.middle()?;
    work.spend(paths.len(), 1)?;
    // From a point beside the box of all the fills, they are in less than half a turn.
    let Some(all) = extents(paths.iter()) else { return Some(None) };
    if apart((from, from), all, join) {
        return Some(None);
    }
    let mut near = Vec::new();
    for path in paths {
        if counts(path, chains, (id, place.parent), join, work)? {
            near.push(path);
        }
    }
    let size = near.iter().fold(ring.size(), |sum, p| sum.saturating_add(p.ring.size()));
    let (mut seen, mut hits) = (vec![false; near.len()], 0);
    for k in 0..RAYS {
        work.spend(size, 1)?;
        // Not along the axes, where the edges of a drawing are.
        let (sin, cos) = ((f64::from(k) + 0.37) / f64::from(RAYS) * TAU).sin_cos();
        let own = ring.on_ray(from, (cos, sin));
        let mut first: Option<(f64, usize)> = None;
        for (i, path) in near.iter().enumerate() {
            let least = 4.0 * (join + ring.error + path.ring.error);
            for fill in path.ring.on_ray(from, (cos, sin)).into_iter().filter(|fill| outside(*fill, &own, least)) {
                if first.is_none_or(|(at, _)| fill.0 < at) {
                    first = Some((fill.0, i));
                }
            }
        }
        let Some((at, i)) = first else { continue };
        let start = Point2::new(from.x + at * cos, from.y + at * sin);
        if place.role == LoopRole::Outer || !drawn(start, near[i].ring.error, chains, join, work)? {
            seen[i] = true;
            hits += 1;
        }
    }
    if 2 * hits < RAYS {
        return Some(None);
    }
    let met = || near.iter().zip(&seen).filter(|(_, seen)| **seen).map(|(path, _)| *path);
    let doubt = met().next().zip(extents(met())).map(|(first, (lo, hi))| HatchDoubt { hatch: first.hatch, why: HatchFault::Round { lo, hi } });
    Some(doubt)
}

/// Whether a chain is drawn at `p`, where a fill with the error `error` starts.
fn drawn(p: Point2, error: f64, chains: &[(&ClosedChain, Ring)], join: f64, work: &mut Work) -> Option<bool> {
    work.spend(chains.len(), 1)?;
    for (_, ring) in chains {
        let tol = 4.0 * (join + ring.error + error);
        if !apart((p, p), (ring.lo, ring.hi), tol) {
            work.spend(ring.size(), 1)?;
            if ring.distance(p) <= tol {
                return Some(true);
            }
        }
    }
    Some(false)
}

/// Whether the fill `path` can be the outline of a part with the chain `id` in it. A section fill in
/// another part that is drawn, or on the other side of the contour round `id`, is not.
fn counts(path: &Undrawn, chains: &[(&ClosedChain, Ring)], (id, parent): (ChainId, Option<ChainId>), join: f64, work: &mut Work) -> Option<bool> {
    let fill = &path.ring;
    work.spend(chains.len(), 1)?;
    for (chain, ring) in chains {
        let tol = join + ring.error + fill.error;
        if Some(chain.id) == parent {
            if apart((ring.lo, ring.hi), (fill.lo, fill.hi), 0.0) || !ring.takes_of(fill, true, tol, work)? {
                return Some(false);
            }
        } else if chain.id != id && nesting(chain).is_some_and(|n| n.parent == parent) {
            let boxed = fill.lo.x >= ring.lo.x - tol && fill.lo.y >= ring.lo.y - tol && fill.hi.x <= ring.hi.x + tol && fill.hi.y <= ring.hi.y + tol;
            if boxed && !ring.takes_of(fill, false, tol, work)? {
                return Some(false);
            }
        }
    }
    Some(true)
}

/// Whether more than `least` of `fill` is in none of the parts `own`, which are in their order.
fn outside(fill: (f64, f64), own: &[(f64, f64)], least: f64) -> bool {
    let mut at = fill.0;
    for (from, to) in own {
        if from.min(fill.1) - at > least {
            return true;
        }
        at = at.max(*to);
    }
    fill.1 - at > least
}

fn extents<'a>(paths: impl Iterator<Item = &'a Undrawn>) -> Option<(Point2, Point2)> {
    paths.map(|p| (p.ring.lo, p.ring.hi)).reduce(|a, b| {
        (Point2::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)), Point2::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)))
    })
}
