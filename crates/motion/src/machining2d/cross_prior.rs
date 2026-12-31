//! The crossing law for moves that are not posted yet: does a candidate
//! (an entry helix, a link) cross a feed that the path already holds?
//! Split from `arc_cross.rs` for the 400-line law (#7121).
//!
//! A pocket asks this for each helix place it tries, at each pass start of
//! each level, against the whole path so far. So the earlier moves are
//! read one time for each question, and a move whose box is apart from
//! the candidate's box is left before its arc is cut into chords. The law
//! refuses a pair with separate boxes itself, so the answer is the same.
//!
//! Provenance: the orientation predicate of plane geometry (O'Rourke,
//! "Computational Geometry in C") and the box rejection test of every
//! broad phase (Franklin 1989, Auto-Carto 9); no vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;

use super::arc_cross::{orient, z_depths_overlap};
use super::arcs::ARC_FIT_TOL;

/// Shared-vertex snap matching `verify::crossing::CROSSING_TOUCH` (mm).
const CROSSING_TOUCH_SQ: f64 = 1e-18;

/// How far apart (mm) two boxes are before the earlier move is left: over
/// the 1e-9 of [`proper_cross_touch`] and over the float noise of a point
/// computed on an arc.
const APART: f64 = 1e-6;

/// True proper crossing between XY segments `(a0, a1)` and `(b0, b1)`,
/// treating vertices within `1e-9` as a shared-endpoint touch (#1129).
fn proper_cross_touch(a0: Point2, a1: Point2, b0: Point2, b1: Point2) -> bool {
    if a0.x.max(a1.x) < b0.x.min(b1.x) - 1e-9
        || a0.x.min(a1.x) > b0.x.max(b1.x) + 1e-9
        || a0.y.max(a1.y) < b0.y.min(b1.y) - 1e-9
        || a0.y.min(a1.y) > b0.y.max(b1.y) + 1e-9
    {
        return false;
    }
    let touch = [a0, a1].iter().any(|p| [b0, b1].iter().any(|q| (p.x - q.x).powi(2) + (p.y - q.y).powi(2) <= CROSSING_TOUCH_SQ));
    if touch {
        return false;
    }
    let (oa, ob) = (orient(a0, a1, b0), orient(a0, a1, b1));
    let (oc, od) = (orient(b0, b1, a0), orient(b0, b1, a1));
    oa != 0.0 && ob != 0.0 && oc != 0.0 && od != 0.0 && ((oa > 0.0) != (ob > 0.0)) && ((oc > 0.0) != (od > 0.0))
}

/// One straight piece of the candidate, with the Z ends of its move.
struct Piece {
    a: Point2,
    b: Point2,
    z0: f64,
    z1: f64,
}

/// The box round a candidate: XY and Z.
struct Reach {
    lo: Point2,
    hi: Point2,
    z0: f64,
    z1: f64,
}

impl Reach {
    /// `None` where a coordinate is not finite: then no move is left out.
    fn of(pieces: &[Piece]) -> Option<Self> {
        let inf = f64::INFINITY;
        let mut r = Reach { lo: Point2::new(inf, inf), hi: Point2::new(-inf, -inf), z0: inf, z1: -inf };
        for p in pieces {
            if ![p.a.x, p.a.y, p.b.x, p.b.y, p.z0, p.z1].iter().all(|v| v.is_finite()) {
                return None;
            }
            r.lo = Point2::new(r.lo.x.min(p.a.x).min(p.b.x), r.lo.y.min(p.a.y).min(p.b.y));
            r.hi = Point2::new(r.hi.x.max(p.a.x).max(p.b.x), r.hi.y.max(p.a.y).max(p.b.y));
            r.z0 = r.z0.min(p.z0).min(p.z1);
            r.z1 = r.z1.max(p.z0).max(p.z1);
        }
        Some(r)
    }

    /// The whole of `m` is apart from this box, so no piece crosses it. A
    /// flat arc lies in the disc about its centre through its farther end
    /// (its radius runs from one end's to the other's). An upright arc is
    /// judged on Z only.
    fn misses(&self, m: &Move) -> bool {
        if m.from.z.max(m.to.z) < self.z0 || m.from.z.min(m.to.z) > self.z1 {
            return true;
        }
        let (lo, hi) = match m.arc {
            None => (
                Point2::new(m.from.x.min(m.to.x), m.from.y.min(m.to.y)),
                Point2::new(m.from.x.max(m.to.x), m.from.y.max(m.to.y)),
            ),
            Some(arc) if arc.plane.is_xy() => {
                let c = arc.center;
                let r = (m.from.x - c.x).hypot(m.from.y - c.y).max((m.to.x - c.x).hypot(m.to.y - c.y));
                (Point2::new(c.x - r, c.y - r), Point2::new(c.x + r, c.y + r))
            }
            Some(_) => return false,
        };
        hi.x < self.lo.x - APART || lo.x > self.hi.x + APART || hi.y < self.lo.y - APART || lo.y > self.hi.y + APART
    }
}

/// Does a piece cross a `Feed` move of `prior` under the verifier's law?
fn pieces_cross(pieces: &[Piece], prior: &[Move]) -> bool {
    if pieces.is_empty() {
        return false;
    }
    let reach = Reach::of(pieces);
    prior.iter().any(|m| {
        if m.kind != MoveKind::Feed || reach.as_ref().is_some_and(|r| r.misses(m)) {
            return false;
        }
        let chords = m.chords(ARC_FIT_TOL);
        pieces.iter().any(|p| {
            z_depths_overlap(p.z0, p.z1, m.from.z, m.to.z)
                && chords.iter().any(|&(b0, b1)| proper_cross_touch(p.a, p.b, b0, b1))
        })
    })
}

/// Does a candidate straight segment `(a0 -> a1)` over `[az0, az1]`
/// cross any prior `Feed` move in `prior` under the verifier's law?
pub(crate) fn seg_crosses_prior(a0: Point2, a1: Point2, az0: f64, az1: f64, prior: &[Move]) -> bool {
    pieces_cross(&[Piece { a: a0, b: a1, z0: az0, z1: az1 }], prior)
}

/// Does any `Feed` move in `cand` cross any prior `Feed` move in `prior`?
pub(crate) fn moves_cross_prior(cand: &[Move], prior: &[Move]) -> bool {
    let pieces: Vec<Piece> = cand
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .flat_map(|m| m.chords(ARC_FIT_TOL).into_iter().map(|(a, b)| Piece { a, b, z0: m.from.z, z1: m.to.z }))
        .collect();
    pieces_cross(&pieces, prior)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::geometry::Point3;

    /// The law with no box: each piece against each earlier feed.
    fn all_pairs(cand: &[Move], prior: &[Move]) -> bool {
        let feeds = |ms: &[Move]| ms.iter().filter(|m| m.kind == MoveKind::Feed).copied().collect::<Vec<_>>();
        feeds(cand).iter().any(|c| {
            feeds(prior).iter().any(|m| {
                z_depths_overlap(c.from.z, c.to.z, m.from.z, m.to.z)
                    && c.chords(ARC_FIT_TOL).iter().any(|&(a0, a1)| {
                        m.chords(ARC_FIT_TOL).iter().any(|&(b0, b1)| proper_cross_touch(a0, a1, b0, b1))
                    })
            })
        })
    }

    /// A small repeatable number source (xorshift), `0.0..1.0`.
    fn next(s: &mut u64) -> f64 {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s >> 11) as f64 / (1u64 << 53) as f64
    }

    /// `n` feeds from a random place: lines, flat arcs and helix turns,
    /// level or descending, some on one shared plane.
    fn walk(s: &mut u64, n: usize, span: f64) -> Vec<Move> {
        let z = |s: &mut u64| -(next(s) * 4.0).floor() * 0.5;
        let start = Point3::new(next(s) * span, next(s) * span, z(s));
        let mut b = PathBuilder::new(start);
        for _ in 0..n {
            let at = b.at();
            let zn = if next(s) < 0.5 { at.z } else { z(s) };
            if next(s) < 0.5 {
                let to = Point3::new(at.x + next(s) - 0.5, at.y + next(s) - 0.5, zn);
                b.push(MoveKind::Feed, to, Some(100.0));
            } else {
                let (r, t, w) = (0.05 + next(s) * 0.4, next(s) * std::f64::consts::TAU, 0.3 + next(s) * 5.5);
                let c = Point2::new(at.x + r * t.cos(), at.y + r * t.sin());
                let e = t + std::f64::consts::PI + w;
                let to = Point3::new(c.x + r * e.cos(), c.y + r * e.sin(), zn);
                b.push_arc(MoveKind::Feed, to, Some(100.0), c, next(s) < 0.5);
            }
        }
        b.finish().moves
    }

    /// #7121: the box only leaves moves that the law refuses. The answer
    /// is the all-pairs answer on random lines, arcs and helix turns, with
    /// many crossings and many misses in the set.
    #[test]
    fn the_box_gives_the_all_pairs_answer() {
        let mut s = 0x9E37_79B9_7F4A_7C15;
        let mut seen = [0usize; 2];
        for k in 0..4000 {
            let span = [0.2, 0.8, 3.0][k % 3];
            let (cand, prior) = (walk(&mut s, 3, span), walk(&mut s, 8, span));
            let want = all_pairs(&cand, &prior);
            assert_eq!(moves_cross_prior(&cand, &prior), want, "case {k}: {cand:?} over {prior:?}");
            seen[usize::from(want)] += 1;
        }
        assert!(seen.iter().all(|&n| n > 500), "the cases must hold both answers: {seen:?}");
    }

    /// A bulge past both ends of an arc is in its box: a feed that crosses
    /// only the far side of a half circle is found.
    #[test]
    fn a_feed_across_the_far_side_of_an_arc_is_a_crossing() {
        let mut b = PathBuilder::new(Point3::new(1.0, 0.0, -1.0));
        b.push_arc(MoveKind::Feed, Point3::new(-1.0, 0.0, -1.0), Some(100.0), Point2::new(0.0, 0.0), true);
        let arc = b.finish().moves;
        let at = |x: f64, z| seg_crosses_prior(Point2::new(x, 0.9), Point2::new(x, 1.1), z, z, &arc);
        assert!(at(0.1, -1.0), "through the top of the half circle");
        assert!(!at(0.1, -2.0), "on a different plane");
        assert!(!at(1.5, -1.0), "beside it");
    }
}
