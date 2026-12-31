//! What a drawing's chains do not hold (#9556): each chain with two free ends, and each piece
//! that is in no chain, with its place. A cut that takes "the whole drawing" reads this list,
//! because the closed chains alone do not say that an outline is missing.
//!
//! A repeat of kept geometry is no fault: nothing of the drawing is lost. A piece within the
//! join tolerance is no fault by itself (#5610): its loop is kept, or it is a dot. A run of such
//! pieces is one when it stands between two free ends, because it holds the outline open there,
//! or when it goes farther than [`DETAIL`] tolerances from the chain that it touches (#9574).
//!
//! Provenance: our own reading of the chainer's result (issue 1861); no vendor material.

use super::connect::{clusters, end_point};
use super::curve::{Piece, dist};
use super::{Budget, ChainError, ChainId, ChainSegment, SketchChains, WORK_LIMIT};
use crate::drawing::LayeredEntity as LayeredPrimitive;
use crate::geo2d::Point2;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// A run of short pieces that stays within this many join tolerances of a joint or of an end of
/// a kept chain is a lost detail there, and no lost outline.
const DETAIL: f64 = 2.0;

/// One fault of a drawing's outlines. Points are in millimetres, as the primitives are.
#[derive(Clone, Debug, PartialEq)]
pub enum OutlineFault {
    /// Geometry that is in no chain, at the place that names it best.
    Lost {
        layer: String,
        at: Point2,
        error: ChainError,
    },
    /// A chain with two free ends. [`SketchChains::gap_of`] has its gap.
    Open {
        chain: ChainId,
        layer: String,
        /// The pieces within the join tolerance that import left out at one of its ends.
        left_out: Option<LeftOut>,
    },
}

/// A run of pieces within the join tolerance that was left out at the free end `from`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeftOut {
    pub from: Point2,
    /// The free end on the other side of the run, or the farthest point of the run.
    pub to: Point2,
    pub pieces: usize,
    /// The run stands between two free ends, so it holds the outline open. If not, it is a lost
    /// part of an open run.
    pub between: bool,
}

/// The faults of `chains`, which `chain` made of `primitives` with `tol`: lost geometry first,
/// then the open chains, then lost runs of short pieces. `Err` only over the work limit, or for
/// primitives that `chain` refuses too.
pub fn outline_faults(
    primitives: &[LayeredPrimitive],
    chains: &SketchChains,
    tol: f64,
) -> Result<Vec<OutlineFault>, ChainError> {
    let piece_of = |index: usize| {
        primitives
            .get(index)
            .map(|p| Piece::from_primitive(index, &p.primitive))
            .transpose()
    };
    let mut out = Vec::new();
    let mut layers: BTreeMap<&str, Vec<(usize, Piece)>> = BTreeMap::new();
    for rejected in &chains.rejected {
        let Some(&first) = rejected.primitives.first() else {
            continue;
        };
        let Some(piece) = piece_of(first)? else {
            continue;
        };
        match rejected.error {
            ChainError::DuplicatePrimitive { .. } | ChainError::DuplicateChain { .. } => continue,
            ChainError::DegenerateSegment { .. } if rejected.primitives.len() == 1 => {
                layers
                    .entry(&rejected.layer)
                    .or_default()
                    .push((first, piece));
                continue;
            }
            _ => {}
        }
        out.push(OutlineFault::Lost {
            layer: rejected.layer.clone(),
            at: place(&rejected.error, &piece),
            error: rejected.error.clone(),
        });
    }

    let mut left_out = vec![None; chains.open.len()];
    let mut budget = Budget(WORK_LIMIT);
    let mut runs = Vec::new();
    for (layer, shorts) in layers {
        runs.extend(read_runs(
            layer,
            shorts,
            chains,
            tol,
            &mut budget,
            &mut left_out,
        )?);
    }
    for (chain, left_out) in chains.open.iter().zip(left_out) {
        out.push(OutlineFault::Open {
            chain: chain.id,
            layer: chain.layer.clone(),
            left_out,
        });
    }
    out.append(&mut runs);
    Ok(out)
}

/// The lost runs of the short pieces of one layer. A run at a free end goes to the slot of its
/// open chain in `left_out`.
fn read_runs(
    layer: &str,
    shorts: Vec<(usize, Piece)>,
    chains: &SketchChains,
    tol: f64,
    budget: &mut Budget,
    left_out: &mut [Option<LeftOut>],
) -> Result<Vec<OutlineFault>, ChainError> {
    // The short pieces, then each open chain as one line from end to end, then the pieces of
    // all chains for their joints.
    let mut items = shorts;
    let runs_end = items.len();
    let mut open = Vec::new();
    for (i, c) in chains
        .open
        .iter()
        .enumerate()
        .filter(|(_, c)| c.layer == layer)
    {
        open.push(i);
        items.push((i, Piece::line(c.start, c.end)));
    }
    let open_end = items.len();
    let joints = |s: &ChainSegment| (s.primitive, Piece::line(s.start, s.end));
    let closed = chains.closed.iter().filter(|c| c.layer == layer);
    items.extend(closed.flat_map(|c| &c.segments).map(joints));
    let opened = chains.open.iter().filter(|c| c.layer == layer);
    items.extend(opened.flat_map(|c| &c.segments).map(joints));

    let mut lost = Vec::new();
    // The two ends of a short piece are one joint, so a run of them is one cluster.
    for ends in clusters(&items, tol, budget)?.members {
        let at = |end: usize| end_point(&items, end);
        let of_run = || ends.iter().copied().filter(|e| e / 2 < runs_end);
        let Some(first) = of_run().next() else {
            continue;
        };
        let pieces = of_run().map(|e| e / 2).collect::<BTreeSet<_>>().len();
        // The point of the run that is farthest from `p`.
        let farthest = |p: Point2| {
            of_run()
                .filter_map(at)
                .max_by(|a, b| dist(p, *a).total_cmp(&dist(p, *b)))
                .filter(|far| dist(p, *far) > DETAIL * tol)
        };
        let free: Vec<(usize, Point2)> = ends
            .iter()
            .filter(|e| (runs_end..open_end).contains(&(*e / 2)))
            .filter_map(|&e| Some((*open.get(e / 2 - runs_end)?, at(e)?)))
            .collect();
        if free.is_empty() {
            let joint = ends.iter().copied().find(|e| e / 2 >= open_end);
            let is_lost = match joint.and_then(at) {
                Some(p) => farthest(p).is_some(),
                None => span(of_run().filter_map(at)) > tol,
            };
            if let (true, Some(&(primitive, piece))) = (is_lost, items.get(first / 2)) {
                lost.push(OutlineFault::Lost {
                    layer: layer.into(),
                    at: piece.a,
                    error: ChainError::DegenerateSegment { primitive },
                });
            }
            continue;
        }
        budget.spend(free.len().saturating_mul(free.len()))?;
        for (k, &(chain, from)) in free.iter().enumerate() {
            let others = free.iter().enumerate().filter(|(j, _)| *j != k);
            let near = others
                .map(|(_, &(_, p))| p)
                .min_by(|a, b| dist(from, *a).total_cmp(&dist(from, *b)));
            let between = near.is_some();
            let Some(to) = near.or_else(|| farthest(from)) else {
                continue;
            };
            // A run that holds the outline open says more than a lost end.
            if let Some(slot) = left_out.get_mut(chain)
                && slot.is_none_or(|old| between && !old.between)
            {
                *slot = Some(LeftOut {
                    from,
                    to,
                    pieces,
                    between,
                });
            }
        }
    }
    Ok(lost)
}

impl SketchChains {
    /// The gap at which the open chain `id` is not closed: one of its two ends, and the nearest
    /// free end on its layer. That is its own other end, or an end of a different open chain.
    #[must_use]
    pub fn gap_of(&self, id: ChainId) -> Option<(Point2, Point2)> {
        let own = self.open.iter().find(|c| c.id == id)?;
        let mut gap = (own.start, own.end);
        for other in &self.open {
            if other.id == id || other.layer != own.layer {
                continue;
            }
            for from in [own.start, own.end] {
                for to in [other.start, other.end] {
                    if dist(from, to) < dist(gap.0, gap.1) {
                        gap = (from, to);
                    }
                }
            }
        }
        Some(gap)
    }
}

/// The open contour of `faults` with the smallest gap: the pieces that import left out, else the
/// nearest free end on the same layer ([`SketchChains::gap_of`]), of the chain itself or of another
/// one. Two halves of an outline have their own ends far apart, so those do not decide alone.
///
/// The free ends are read from left to right. The ends that stand no farther back than the best gap
/// wait in order of Y, and each new end asks only those above and below it within that gap. Free
/// ends of one layer stand apart by more than the join tolerance, so only a few are there, also when
/// many lines start at one X or at one Y.
#[must_use]
pub fn smallest_gap<'f>(faults: &'f [OutlineFault], chains: &SketchChains) -> Option<&'f OutlineFault> {
    // The gap, the two ends in order of the sort for equal gaps, and the chain to name.
    let mut best: (f64, (usize, usize), Option<ChainId>) = (f64::INFINITY, (0, 0), None);
    let mut stated = HashSet::new();
    for fault in faults {
        if let OutlineFault::Open { chain, left_out: Some(l), .. } = fault
            && l.between
        {
            stated.insert(*chain);
            if dist(l.from, l.to) < best.0 {
                best = (dist(l.from, l.to), (0, 0), Some(*chain));
            }
        }
    }
    let mut ends: Vec<(&str, Point2, ChainId)> =
        chains.open.iter().flat_map(|c| [c.start, c.end].map(|p| (c.layer.as_str(), p, c.id))).collect();
    ends.sort_by(|a, b| a.0.cmp(b.0).then(a.1.x.total_cmp(&b.1.x)).then(a.1.y.total_cmp(&b.1.y)));
    let mut near: BTreeSet<(Ordered, usize)> = BTreeSet::new();
    let mut first = 0;
    for (j, (layer, q, to)) in ends.iter().enumerate() {
        while first < j && (ends[first].0 != *layer || q.x - ends[first].1.x > best.0) {
            near.remove(&(Ordered(ends[first].1.y), first));
            first += 1;
        }
        for &(_, i) in near.range((Ordered(q.y - best.0), 0)..=(Ordered(q.y + best.0), usize::MAX)) {
            let (_, p, id) = &ends[i];
            let gap = dist(*p, *q);
            // A chain with left-out pieces prints those, so the other chain names this gap.
            if let Some(id) = [id, to].into_iter().find(|id| !stated.contains(*id))
                && (gap < best.0 || gap == best.0 && (i, j) < best.1)
            {
                best = (gap, (i, j), Some(*id));
            }
        }
        near.insert((Ordered(q.y), j));
    }
    let id = best.2?;
    faults.iter().find(|f| matches!(f, OutlineFault::Open { chain, .. } if *chain == id))
}

/// A number in the total order, for a sorted set.
#[derive(Clone, Copy)]
struct Ordered(f64);

impl Ord for Ordered {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for Ordered {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Ordered {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Ordered {}

/// The place that names a lost component best; `first` is its first piece.
pub(super) fn place(error: &ChainError, first: &Piece) -> Point2 {
    match *error {
        ChainError::Branch { at, .. } | ChainError::SelfCrossing { at } => at,
        _ => first.a,
    }
}

/// The diagonal of the box round `points`.
fn span(points: impl Iterator<Item = Point2>) -> f64 {
    let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        lo = Point2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    dist(lo, hi)
}
