//! The poses that law (d7) ([`super`], #9056) reads along one rapid. Our own bounded sampling of a straight or turning move ([`super::midpose`]); no vendor material consulted.

use super::super::midpose::{self, Pose};
use super::super::rapid_stack_lean_turn::{half_turn_in_b, unit, ways_about_x, OVER_AND_UNDER};
use super::super::upright::is_upright;
use super::At;

use crate::cl::Move;
use crate::geometry::Point3;

/// The longest piece of an upright rapid that is walked at one time, mm: under the
/// count cap of [`midpose`] at its own step.
const PIECE: f64 = 2000.0;
/// The most pieces. A longer rapid has a wider step, and it is read as before.
const MOST_PIECES: usize = 16;
/// The largest X of the two axes at which the ways over the tip and under it are read on one
/// lattice with the canonical way, as since #9729. Over it (#9823) they are read apart: the
/// canonical way goes past a side there, and the three together are too wide for a long tool.
const TOGETHER: f64 = 1e-6;

/// `m` in pieces of [`PIECE`] mm or less where it is a straight upright rapid under one
/// pose (#10002). Each other move is one piece.
fn pieces(m: &Move, pose: (Pose, Pose), a: &[f64; 3]) -> Vec<Move> {
    let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(m.to.z - m.from.z);
    if m.arc.is_some() || !is_upright(a) || midpose::change(pose.0, pose.1).is_some() || !run.is_finite() || run <= PIECE {
        return vec![*m];
    }
    let n = ((run / PIECE).ceil() as usize).clamp(1, MOST_PIECES);
    let at = |k: usize| {
        let t = k as f64 / n as f64;
        Point3::new(m.from.x + t * (m.to.x - m.from.x), m.from.y + t * (m.to.y - m.from.y), m.from.z + t * (m.to.z - m.from.z))
    };
    (0..n).map(|k| Move { from: if k == 0 { m.from } else { at(k) }, to: if k + 1 == n { m.to } else { at(k + 1) }, ..*m }).collect()
}

/// The places of one rapid ([`walks`]).
pub(super) struct Walks {
    /// The tip and the axis along the rapid, both ends of each way included. The first entry
    /// is read together. Each other one is one more way of a half turn about X (#9823, #10007),
    /// far from the first in plan.
    pub(super) ways: Vec<Vec<At>>,
    /// The most travel of the stack's far end between two of them.
    pub(super) widest: f64,
}

/// [`walks`] in one list.
pub(super) fn places(m: &Move, pose: (Pose, Pose), reach: f64, chord_tol: f64) -> Option<(Vec<At>, f64)> {
    walks(m, pose, reach, chord_tol).map(|w| (w.ways.concat(), w.widest))
}

/// The tip and the axis along `m` on each way that a machine can go. `None` where a place or
/// a pose is no number.
pub(super) fn walks(m: &Move, pose: (Pose, Pose), reach: f64, chord_tol: f64) -> Option<Walks> {
    let (a, b) = (unit(pose.0)?, unit(pose.1)?);
    if !reach.is_finite() {
        return None;
    }
    // From a half turn in B on, the letters do not say which way round the machine
    // goes (#8085, #9729): read the canonical way and the other way.
    let two_ways = half_turn_in_b(a, b);
    let mut widest = 0.0f64;
    let mut push_walk = |out: &mut Vec<At>, ivs: Vec<midpose::Interval>| -> Option<()> {
        let last = *ivs.last()?;
        out.reserve(ivs.len() + 1);
        for iv in ivs {
            let run = (iv.p1.x - iv.p0.x).hypot(iv.p1.y - iv.p0.y).hypot(iv.p1.z - iv.p0.z);
            let turn = (iv.a1[0] - iv.a0[0]).hypot(iv.a1[1] - iv.a0[1]).hypot(iv.a1[2] - iv.a0[2]);
            let step = run + reach * turn;
            if !step.is_finite() {
                return None;
            }
            widest = widest.max(step);
            out.push((iv.p0, iv.a0));
        }
        out.push((last.p1, last.a1));
        Some(())
    };
    let mut first = Vec::new();
    for piece in pieces(m, pose, &a) {
        push_walk(&mut first, midpose::even_intervals(&piece, a, b, reach, chord_tol))?;
    }
    if two_ways {
        push_walk(&mut first, midpose::even_intervals_other_way(m, a, b, reach, chord_tol))?;
    }
    let mut sides = Vec::new();
    let together = a[0].abs().max(b[0].abs()) <= TOGETHER;
    // The same turn between two Y walls is about X, and B does not show it.
    for (k, letters) in ways_about_x(a, b).into_iter().enumerate() {
        let ivs = midpose::even_intervals_on(m, letters, reach, chord_tol);
        if together && k < OVER_AND_UNDER {
            push_walk(&mut first, ivs)?;
        } else {
            let mut side = Vec::new();
            push_walk(&mut side, ivs)?;
            sides.push(side);
        }
    }
    let ways = std::iter::once(first).chain(sides).collect();
    Some(Walks { ways, widest })
}
