//! A cut of the program ahead moved to where a copy of a pattern folder has it, and the chain of the world frame
//! that the R plane law reads for each place (#9850). Split out of `copies.rs` for the 400-line limit.
//! Provenance: our own document model of the pattern folders (#3012).

use super::{Chain, MOST_COPIES, MOST_MOVES, Placing, ROUNDING, Segment, V, near, turned, turns_after};
use crate::cl::{Toolpath, transform::translate};
use crate::rest::ahead::Ahead;
use crate::stock_sim::CarryTurn;

/// The direction that the turns take to `v`: they are rigid.
pub(in crate::rest) fn back(turns: &[CarryTurn], v: V) -> V {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| turned(turns, e).iter().zip(v).map(|(a, b)| a * b).sum())
}

/// The moves of `a` moved by `v`; none where they cannot be moved.
pub(in crate::rest) fn moved(a: &Ahead, v: V) -> Option<Ahead> {
    if near(v, [0.0; 3]) {
        return Some(a.clone());
    }
    let mut out = a.clone();
    out.moves = translate(&Toolpath::new(std::mem::take(&mut out.moves)), v).ok()?.moves;
    out.path = v.iter().fold(out.path, |h, v| h.rotate_left(17).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ v.to_bits());
    if out.radius > 0.0 {
        out.radius += ROUNDING;
    }
    Some(out)
}

/// The program ahead in the world frame (#9850 review 6567953595
/// BLOCKER 2): every cutting operation at the places it cuts - an
/// operation of no folder at its own place, one of another folder at the
/// enabled copies' offsets it shows, and one of this folder at the
/// enabled copies' offsets (`numbered_places`). A copy that stands off
/// posts no rapid, so its cut is not in this chain. The R plane law's
/// per-place read asks each enabled place its own question at the
/// operation's own place against this one grid: the world frame answers
/// every place's read at its own offset, where the copy-merged grid
/// answers the folder's. `None` for a carried chain, and where the work
/// is too much: the law then reads no per-place grid.
pub(super) fn unshifted(p: &Placing, chain: &Chain) -> Option<Chain> {
    if chain.crosses() || p.own.len() > MOST_COPIES {
        return None;
    }
    let turns = turns_after(chain);
    let mut work = 0usize;
    let mut segments = Vec::with_capacity(chain.segments.len());
    for (s, t) in chain.segments.iter().zip(&turns) {
        let mut ops = Vec::new();
        for a in s.ops.iter().filter(|a| a.cut) {
            let places: Vec<V> = if p.with(a) {
                p.own.iter().skip(usize::from(p.first_off)).map(|(_, c)| *c).collect()
            } else {
                p.places(a)
            };
            for place in places {
                let Some(a) = moved(a, back(t, place)) else { continue };
                work = work.saturating_add(a.moves.len());
                if work > MOST_MOVES {
                    return None;
                }
                ops.push(a);
            }
        }
        segments.push(Segment { setup: s.setup.clone(), turn: s.turn, ops });
    }
    Some(Chain { segments })
}
