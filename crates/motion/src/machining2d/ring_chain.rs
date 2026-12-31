//! The one ring family and the one chain law of the old 2D planner (#3753):
//! the Waterline rings, the clipped rest rings and the Zigzag closing rings
//! read them from here.
//!
//! Provenance: our own Waterline planner (`waterscan.rs`, M8.1, #7121),
//! moved here without a change of output; clean-room, no vendor material
//! consulted.

use crate::geo2d::{Loop, Point2, Region};

use super::face::GenError;
use super::ring::dist;
use super::slots::chord_clears;
use super::waterscan::chord_crosses_path;

/// One cut piece of a level: a whole ring, or a part of ring `k` that a
/// clip left open. `pts` is never empty.
pub(super) struct Piece {
    pub k: u32,
    pub pts: Vec<Point2>,
    pub closed: bool,
}

impl Piece {
    pub(super) fn start(&self) -> Point2 {
        self.pts[0]
    }

    /// Where the cut of the piece ends: a closed ring lands on its start.
    fn end(&self) -> Point2 {
        if self.closed {
            self.pts[0]
        } else {
            self.pts.last().copied().unwrap_or(self.pts[0])
        }
    }
}

/// A loop's points in travel order: as wound for climb, reversed for
/// conventional.
pub(super) fn travel(points: &[Point2], climb: bool) -> Vec<Point2> {
    if climb {
        points.to_vec()
    } else {
        points.iter().rev().copied().collect()
    }
}

/// Every loop of every ring of `center`, as `(k, points)`: ring k is the
/// area eroded by `k * stepover`, in (offset, |area| descending) order -
/// the nesting order, so a chain step's honest candidates (the adjacent
/// ring of the same family) come first. Offsets are taken from `center`
/// at absolute distances (never buffer-of-buffer), so micron
/// quantization cannot compound across rings.
pub(super) fn ring_family(
    center: &Region,
    stepover: f64,
    climb: bool,
) -> Result<Vec<(u32, Vec<Point2>)>, GenError> {
    let Some((lo, hi)) = center.bounds() else {
        return Err(GenError::Empty("empty pocket region".into()));
    };
    // Erosion by more than the diagonal can never be non-empty; the cap
    // only fires if some Clipper path stops shrinking.
    let cap = (dist(lo, hi) / stepover + 10.0).max(16.0) as u32;
    let mut loops: Vec<(u32, Vec<Point2>)> = Vec::new();
    for k in 0..=cap {
        let ring = if k == 0 {
            center.clone()
        } else {
            center.offset(-f64::from(k) * stepover)?
        };
        if ring.is_empty() {
            return Ok(loops);
        }
        let mut ls: Vec<&Loop> = ring.loops().iter().collect();
        ls.sort_by(|a, b| b.area().abs().total_cmp(&a.area().abs()));
        loops.extend(ls.into_iter().map(|l| (k, travel(l.points(), climb))));
    }
    Err(GenError::Invalid(
        "waterline rings did not converge; check the stepover".into(),
    ))
}

/// M8.1: roughing order, interior-out. Rings are listed wall-first (k
/// ascending), which made `passes[0]` the OUTERMOST loop - every level's
/// first contact a dive onto the finished wall, and the entry family's
/// links starting from the worst spot the floor has. Reversing the
/// listing (a stable sort on descending offset, so same-ring families
/// keep their area order) seeds every chain in the core and walks it
/// outward: the first dive lands where the disc has room, the wall pass
/// comes last, earned, over floor its neighbours already cleared. Ring
/// geometry and the chaining laws are direction-blind - a chord between
/// adjacent offsets is the same chord either way; only the walking order
/// differs. FINISH waterline lives in `machining3d::rings` and is not
/// touched here.
pub(super) fn interior_out(pieces: &mut [Piece]) {
    pieces.sort_by_key(|p| std::cmp::Reverse(p.k));
}

/// Chain the pieces in listed order. A chord to a piece's entry point
/// must clear `area` and properly cross neither any piece of the level
/// nor any chord of its own chain (earlier join chords are real cut
/// paths too; chords against pieces is the global test, so the chain's
/// pieces need no separate pass). Candidates are pruned to the
/// neighbouring offsets: a valid chord reaches only the adjacent ring of
/// its family, and anything farther would cross a ring in between -
/// refusing those by geometry, not by search, keeps the level quadratic
/// in rings, not cubic.
///
/// `homes` names the connected part of `area` that holds each piece
/// (#7121): a pair with two different known homes is skipped before the
/// `chord_clears` walk, which would refuse it. An unknown home (`None`,
/// or an index past the list) skips nothing.
///
/// One pair class cannot be judged at acceptance time: a chord built by
/// a chain seeded later may cross a chord of a finished chain without
/// touching any loop. On a boss, a ring family that shatters into
/// slivers links its entries with chords running along the shattered
/// ring's wall, and those cross the spiral's closing chords - neither
/// chord meets a loop edge anywhere, so acceptance sees nothing. Hence
/// chains are built first, every pair of chords from different chains is
/// then tested, and a crossing is resolved by cutting the later-listed
/// chord: the two pieces it linked end up in separate passes and the
/// caller hops between them with a rapid, which cuts nothing. Cutting
/// cannot create a crossing (chord sets only shrink), so this converges.
pub(super) fn chain_pieces(pieces: &[Piece], area: &Region, homes: &[Option<u32>]) -> Vec<Vec<usize>> {
    let home = |i: usize| homes.get(i).copied().flatten();
    let mut used = vec![false; pieces.len()];
    let mut chains: Vec<Vec<usize>> = Vec::new();
    for i in 0..pieces.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut chain = vec![i];
        while let Some(&last) = chain.last() {
            let prev = pieces[last].end();
            let last_k = pieces[last].k;
            let mine = chain_chords(pieces, &chain);
            let next = (0..pieces.len()).find(|&j| {
                if used[j] || pieces[j].k.abs_diff(last_k) > 1 {
                    return false;
                }
                if let (Some(a), Some(b)) = (home(last), home(j))
                    && a != b
                {
                    return false;
                }
                let entry = pieces[j].start();
                chord_clears(area, prev, entry)
                    && !pieces.iter().any(|p| chord_crosses_path(prev, entry, &p.pts, p.closed))
                    && !mine.iter().any(|&(a, b)| chord_crosses_path(prev, entry, &[a, b], false))
            });
            let Some(j) = next else { break };
            used[j] = true;
            chain.push(j);
        }
        chains.push(chain);
    }
    cut_crossed_chords(pieces, &mut chains);
    chains
}

/// The sweep of [`chain_pieces`] over the chords of different chains.
fn cut_crossed_chords(pieces: &[Piece], chains: &mut Vec<Vec<usize>>) {
    loop {
        let mut victim = None;
        let mut chords: Vec<(usize, usize, Point2, Point2)> = Vec::new();
        for (ci, ch) in chains.iter().enumerate() {
            for (w, &(a, b)) in chain_chords(pieces, ch).iter().enumerate() {
                chords.push((ci, w, a, b));
            }
        }
        'sweep: for x in 0..chords.len() {
            for y in x + 1..chords.len() {
                if chords[x].0 == chords[y].0 {
                    continue;
                }
                if chord_crosses_path(chords[x].2, chords[x].3, &[chords[y].2, chords[y].3], false) {
                    // Cut the later-listed chord: x < y in chain-then-
                    // join order, and chords inside one chain cannot
                    // cross by the acceptance test above.
                    victim = Some((chords[y].0, chords[y].1));
                    break 'sweep;
                }
            }
        }
        let Some((ci, w)) = victim else { break };
        let tail = chains[ci].split_off(w + 1);
        chains.push(tail);
    }
}

/// The join chords of a chain: one per consecutive pair, running from
/// the end of the earlier piece to the start of the next. These are cut
/// paths exactly like the walks between them.
fn chain_chords(pieces: &[Piece], chain: &[usize]) -> Vec<(Point2, Point2)> {
    chain
        .windows(2)
        .map(|w| (pieces[w[0]].end(), pieces[w[1]].start()))
        .collect()
}

/// The points of one chain as one pass: each piece in turn, a closed one
/// back to its start.
pub(super) fn chain_pass(pieces: &[Piece], chain: &[usize]) -> Vec<Point2> {
    let mut cur: Vec<Point2> = Vec::new();
    for &i in chain {
        cur.extend_from_slice(&pieces[i].pts);
        if pieces[i].closed {
            cur.push(pieces[i].start());
        }
    }
    cur
}

#[cfg(test)]
#[path = "ring_chain_tests.rs"]
mod tests;
