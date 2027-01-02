//! Which closed chains of a sketch stand in the boundary of a skipped HATCH that no chain draws
//! (#10168). The nesting does not know such an outline, so the role of those chains is not sure.
//!
//! Provenance: our own design over this crate's sketch chains. The containment test is the winding
//! number, and the distances are those of a point from a line segment (elementary plane geometry).
//!
//! Contract. The answer errs to the question: a chain that crosses such a boundary, an outer chain
//! that the fills of such boundaries go round together ([`round`]), a boundary that could not be
//! read and a drawing above the work limit all give a doubt. A chain beside a boundary, or round
//! it, gets none from it.

mod ring;
mod round;

use crate::drawing::{Entity2D, HatchVertex, ImportSummary, MAX_HATCH_VERTICES, SkippedHatch};
use crate::dxf::bulge_segment;
use crate::geo2d::Point2;
use crate::sketch_chains::{ChainId, ClosedChain, SketchChainRef, SketchChains};
use ring::{Ring, Work};
use round::Undrawn;
use std::collections::BTreeMap;

/// The comparisons that one drawing may spend.
const WORK: usize = 200_000_000;

/// Why the role of a closed chain is not sure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HatchDoubt {
    /// The index of the hatch in the import summary.
    pub hatch: usize,
    pub why: HatchFault,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HatchFault {
    /// The chain is in a boundary path that no chain draws. The extents of that path, in mm.
    Undrawn { lo: Point2, hi: Point2 },
    /// The fills of boundary paths that no chain draws go round the chain, or round a chain that it
    /// stands in. The extents of those paths together, in mm.
    Round { lo: Point2, hi: Point2 },
    /// The boundary could not be read.
    Unread,
    /// The drawing is too large to compare its hatches with its chains.
    TooComplex,
}

/// The pieces of a closed path; `None` when one of them is not usable.
fn pieces(path: &[HatchVertex]) -> Option<Vec<Entity2D>> {
    let next = |i: usize| path.get(i + 1).or(path.first());
    let piece = |(i, v): (usize, &HatchVertex)| bulge_segment(v.at, next(i)?.at, v.bulge);
    if path.len() < 2 { None } else { path.iter().enumerate().map(piece).collect() }
}

/// Whether `hatches` can be stored: stored ones are untrusted, just like the counts of a summary.
pub(crate) fn usable(hatches: &[SkippedHatch]) -> bool {
    let cost = hatches.iter().fold(0_usize, |sum, h| sum.saturating_add(h.cost()));
    // One more than the limit: the reader adds one unread boundary for all that had no room.
    cost <= MAX_HATCH_VERTICES + 1 && hatches.iter().flat_map(|h| h.paths.iter().flatten()).all(|path| pieces(path).is_some())
}

/// `summary` with the lengths of its hatches times `k`. A path that leaves the coordinate range
/// makes its hatch unread.
pub(crate) fn scaled(mut summary: ImportSummary, k: f64) -> ImportSummary {
    for hatch in &mut summary.hatches {
        for v in hatch.paths.iter_mut().flatten().flatten() {
            v.at = Point2::new(v.at.x * k, v.at.y * k);
        }
        if hatch.paths.iter().flatten().any(|path| pieces(path).is_none()) {
            hatch.paths = None;
        }
    }
    summary
}

fn apart(a: (Point2, Point2), b: (Point2, Point2), by: f64) -> bool {
    a.1.x + by < b.0.x || b.1.x + by < a.0.x || a.1.y + by < b.0.y || b.1.y + by < a.0.y
}

/// The doubt of each closed chain that has one.
pub(crate) fn doubts(hatches: &[SkippedHatch], chains: &SketchChains, join: f64) -> BTreeMap<ChainId, HatchDoubt> {
    let mut out = BTreeMap::new();
    if hatches.is_empty() {
        return out;
    }
    let ring = |c| {
        let r = SketchChainRef::Closed(c);
        Some((c, Ring::new(r.sample(join), r.chord_error(join))?))
    };
    let rings: Vec<(&ClosedChain, Ring)> = chains.closed.iter().filter_map(ring).collect();
    let mut work = Work(WORK);
    let (mut rest, mut undrawn) = (None, Vec::new());
    for (hatch, h) in hatches.iter().enumerate() {
        let done = h.paths.as_ref().map(|paths| {
            paths.iter().try_for_each(|path| {
                undrawn.extend(compare(path, hatch, &rings, join, &mut work, &mut out)?);
                Some(())
            })
        });
        match done {
            Some(Some(())) => {}
            // Every chain without a named place gets this one.
            Some(None) => {
                rest = Some(HatchDoubt { hatch, why: HatchFault::TooComplex });
                break;
            }
            None => rest = rest.or(Some(HatchDoubt { hatch, why: HatchFault::Unread })),
        }
    }
    if rest.is_none() && round::doubts(&undrawn, &rings, join, &mut work, &mut out).is_none() {
        rest = Some(HatchDoubt { hatch: 0, why: HatchFault::TooComplex });
    }
    if let Some(doubt) = rest {
        for chain in &chains.closed {
            out.entry(chain.id).or_insert(doubt);
        }
    }
    out
}

/// Give a doubt to each ring that stands in `path`, when no ring draws that path. The answer is the
/// path if none does; `None` when the work limit ends the comparison.
fn compare(
    path: &[HatchVertex],
    hatch: usize,
    rings: &[(&ClosedChain, Ring)],
    join: f64,
    work: &mut Work,
    out: &mut BTreeMap<ChainId, HatchDoubt>,
) -> Option<Option<Undrawn>> {
    let edge = Ring::of_path(path, join / 4.0, work)?;
    let extents = (edge.lo, edge.hi);
    work.spend(rings.len(), 2)?;
    let near = |a: Point2, b: Point2, tol: f64| (a.x - b.x).abs() <= tol && (a.y - b.y).abs() <= tol;
    for (_, ring) in rings {
        let tol = join + ring.error + edge.error;
        if near(ring.lo, edge.lo, tol) && near(ring.hi, edge.hi, tol) && ring.same(&edge, tol, work)? {
            return Some(None);
        }
    }
    for (chain, ring) in rings {
        let tol = join + ring.error + edge.error;
        if out.contains_key(&chain.id) || apart((ring.lo, ring.hi), extents, 0.0) {
            continue;
        }
        work.spend(ring.size(), 1)?;
        for (a, b) in ring.edges() {
            let around = (Point2::new(a.x.min(b.x), a.y.min(b.y)), Point2::new(a.x.max(b.x), a.y.max(b.y)));
            if !apart(around, extents, 0.0) && edge.takes((a, b), true, tol, work)? {
                out.insert(chain.id, HatchDoubt { hatch, why: HatchFault::Undrawn { lo: edge.lo, hi: edge.hi } });
                break;
            }
        }
    }
    Some(Some(Undrawn { hatch, ring: edge }))
}
