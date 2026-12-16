//! The crossing law on walks with corner arcs (#1733 arc turns, #2317).
//! `arc_cross` gives a crossing arc back to its pass's own chords, and
//! can only map a walk whose vertices are the pass's. A rounded walk is
//! not such a walk, so the law here keeps the walks as fitted (`base`)
//! and rounds them again each round:
//!
//! - a corner arc that crosses another feed is refused alone: its corner
//!   stays sharp (counted `crossed` in the fillet tally), every other
//!   corner of the pass keeps its arc;
//! - a fitted arc that crosses (trimmed by a corner arc or not) is given
//!   back to the plan's chords in `base`, by `arc_cross::refuse`;
//! - the walks are rounded and posted again, [`CROSS_ROUNDS`] times at
//!   most; past that no corner is rounded and the plain law
//!   (`arc_cross::post_crossing_free`) holds on the fitted walks.
//!
//! The path returned is one the law read with no crossing, or the plain
//! law's own answer. A corner arc that only touches the tangent at its
//! end is no crossing (`arc_touch`, with its bound).
//!
//! Provenance: ours, the refusal loop of `arc_cross` (orientation
//! predicate, O'Rourke; uniform grid, Franklin 1989) over the tangent
//! circle of `fillet.rs`; clean-room, no vendor material consulted.

use std::collections::HashSet;

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::Point2;

use super::arc_cross::{CROSS_ROUNDS, Key, crossing_arcs, key, own_keys, post_crossing_free, refuse};
use super::arc_proof::ProofTally;
use super::arcs::{ARC_FIT_TOL, Seg};
use super::fillet::{Legal, Source, Traced, fillet_corners_except};
use super::fillet_tally::{FilletTally, fillet_floor};

/// The corner arcs asked for: the radius and where an arc may stand.
pub(super) struct Blend<'a> {
    pub(super) rho: f64,
    pub(super) legal: Legal<'a>,
}

/// A corner of a pass: the pass and the corner point, as bits.
type Corner = (usize, u64, u64);

/// The corners the law keeps sharp.
#[derive(Clone, Default)]
pub(super) struct Bans {
    corners: HashSet<Corner>,
    all: bool,
}

impl Bans {
    pub(super) fn ban(&mut self, pass: usize, at: Point2) {
        self.corners.insert((pass, at.x.to_bits(), at.y.to_bits()));
    }
}

/// The walks rounded: the walks, the fillet books, and each added or
/// trimmed arc with its pass.
pub(super) struct Rounded {
    pub(super) runs: Vec<Vec<Seg>>,
    pub(super) tally: FilletTally,
    trace: Vec<(usize, Traced)>,
}

impl Rounded {
    /// The fillet notes, as the pocket family words them.
    pub(super) fn notes(&self) -> Vec<String> {
        self.tally.notes("pass", fillet_floor(ARC_FIT_TOL))
    }
}

/// Round every pass's walk (`base[i]` walks `passes[i]` past its first
/// point), the banned corners kept sharp.
pub(super) fn round_walks(passes: &[Vec<Point2>], base: &[Vec<Seg>], blend: &Blend, bans: &Bans) -> Rounded {
    let mut out = Rounded { runs: Vec::with_capacity(base.len()), tally: FilletTally::default(), trace: Vec::new() };
    for (i, (pass, walk)) in passes.iter().zip(base).enumerate() {
        let Some(first) = pass.first() else {
            out.runs.push(Vec::new());
            continue;
        };
        let banned = |v: Point2| bans.all || bans.corners.contains(&(i, v.x.to_bits(), v.y.to_bits()));
        let (walk, t, trace) = fillet_corners_except(walk, *first, blend.rho, ARC_FIT_TOL, &blend.legal, &banned);
        out.tally.add(t);
        out.trace.extend(trace.into_iter().map(|t| (i, t)));
        out.runs.push(walk);
    }
    out
}

/// Round `base`, post it (`post` lays the walks onto a builder standing
/// where `b` does, the fillet notes on it) and hold the crossing law on
/// the result, one corner arc at a time (module doc).
pub(super) fn post_blended_crossing_free(
    b: PathBuilder,
    passes: &[Vec<Point2>],
    mut base: Vec<Vec<Seg>>,
    blend: &Blend,
    seed_bans: &Bans,
    tally: &mut ProofTally,
    post: impl Fn(&mut PathBuilder, Option<&[Vec<Seg>]>),
) -> Toolpath {
    let noted = |r: &Rounded| {
        let mut bb = b.clone();
        for n in r.notes() {
            bb.note(n);
        }
        bb
    };
    let mut bans = seed_bans.clone();
    for round in 0..=CROSS_ROUNDS {
        let rounded = round_walks(passes, &base, blend, &bans);
        let mut bb = noted(&rounded);
        post(&mut bb, Some(rounded.runs.as_slice()));
        let path = bb.finish();
        let keys = own_keys(&rounded.runs);
        let traced: Vec<(Key, usize, &Source)> =
            rounded.trace.iter().map(|(i, t)| (key(t.to, t.center, t.ccw), *i, &t.source)).collect();
        let blends: HashSet<Key> =
            traced.iter().filter(|(.., s)| matches!(s, Source::Corner(_))).map(|(k, ..)| *k).collect();
        let crossing = if keys.is_empty() { HashSet::new() } else { crossing_arcs(&path, &keys, &blends) };
        if crossing.is_empty() {
            return path;
        }
        if round == CROSS_ROUNDS {
            break;
        }
        // A corner arc: its corner stays sharp. A fitted arc - by its
        // own key, or by the key it had before a corner arc trimmed it -
        // goes back to the plan's chords.
        let mut fitted: HashSet<Key> = crossing.clone();
        for (k, i, source) in &traced {
            if !crossing.contains(k) {
                continue;
            }
            fitted.remove(k);
            match source {
                Source::Corner(v) => {
                    bans.corners.insert((*i, v.x.to_bits(), v.y.to_bits()));
                }
                Source::Trimmed(to) => {
                    fitted.insert((to.x.to_bits(), to.y.to_bits(), k.2, k.3, k.4));
                }
            }
        }
        if !fitted.is_empty() {
            refuse(passes, &mut base, &fitted, tally);
        }
    }
    // The rounds are spent: no corner arc, and the plain law on the
    // fitted walks. Every corner that would round is counted `crossed`.
    bans.all = true;
    let rounded = round_walks(passes, &base, blend, &bans);
    post_crossing_free(noted(&rounded), passes, rounded.runs, tally, post)
}

#[cfg(test)]
mod tests {
    use super::super::arcs::push_segs;
    use super::*;
    use crate::cl::MoveKind;
    use crate::geo2d::{Loop, Region};
    use crate::geometry::Point3;

    /// A 10 mm square ring walked from (0, 0), rounded at 1 mm, with one
    /// more feed posted beside it: from (5, y) to (9.5, y) at `dz` over
    /// the ring's plane. The corner at (10, 0) turns on the arc about
    /// (9, 1), which starts tangent on the line y = 0 at (9, 0); its
    /// center and both ends are whole numbers, so the arc has no radius
    /// mismatch and the feed stands exactly `y` inside that tangent.
    /// Returns "does the corner keep its arc" and the notes.
    fn corner_arc_with_a_feed_inside_its_tangent(y: f64, dz: f64) -> (bool, Vec<String>) {
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)].map(|(x, y)| Point2::new(x, y));
        let Ok(square) = Loop::new(pts.to_vec()) else { panic!("loop") };
        let Ok(region) = Region::new(vec![square]) else { panic!("region") };
        let mut pass = pts.to_vec();
        pass.push(pts[0]);
        let base = vec![vec![Seg::Line(pass[1..].to_vec())]];
        let blend = Blend { rho: 1.0, legal: Legal { region: &region, inside: true, air_left: None } };
        let post = |b: &mut PathBuilder, runs: Option<&[Vec<Seg>]>| {
            let Some(segs) = runs.and_then(|r| r.first()) else { return };
            push_segs(b, segs, -1.0, 500.0);
            b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 5.0), None);
            b.push(MoveKind::Rapid, Point3::new(5.0, y, 5.0), None);
            b.push(MoveKind::Feed, Point3::new(5.0, y, -1.0 + dz), Some(100.0));
            b.push(MoveKind::Feed, Point3::new(9.5, y, -1.0 + dz), Some(500.0));
        };
        let b = PathBuilder::new(Point3::new(0.0, 0.0, -1.0));
        let mut tally = ProofTally::default();
        let path = post_blended_crossing_free(b, &[pass], base, &blend, &Bans::default(), &mut tally, post);
        let arc_about = |x: f64, y: f64| path.moves.iter().any(|m| m.arc.is_some_and(|a| a.center == Point2::new(x, y)));
        assert!(arc_about(9.0, 9.0) && arc_about(1.0, 9.0), "a ban changes no other corner: {:?}", path.notes);
        (arc_about(9.0, 1.0), path.notes)
    }

    /// #2325: the touch bound (`arc_touch::TOUCH`, 1e-5 mm, written out
    /// here so that a changed constant fails), held by the law on a
    /// posted path. A feed inside the end tangent of a corner arc by the
    /// bound or less is a touch and the corner keeps its arc; one step
    /// past the bound, and at the 1e-3 mm of the issue, it is a
    /// crossing: the corner stays sharp and the note says so.
    #[test]
    fn a_feed_inside_the_end_tangent_is_a_crossing_past_the_bound() {
        let refused = |notes: &[String]| notes.iter().any(|n| n.contains("an arc there would cross another feed"));
        let bound: f64 = 1e-5;
        for y in [0.9e-5, bound] {
            let (kept, notes) = corner_arc_with_a_feed_inside_its_tangent(y, 0.0);
            assert!(kept && !refused(&notes), "{y} mm inside the tangent is a touch: {notes:?}");
        }
        for y in [f64::from_bits(bound.to_bits() + 1), 1.1e-5, 1e-3] {
            let (kept, notes) = corner_arc_with_a_feed_inside_its_tangent(y, 0.0);
            assert!(!kept && refused(&notes), "{y} mm inside the tangent is a crossing: {notes:?}");
        }
        // The same feed one plane up crosses nothing: the refusal above
        // is the crossing law's, not the fixture's.
        let (kept, notes) = corner_arc_with_a_feed_inside_its_tangent(1e-3, 1.0);
        assert!(kept && !refused(&notes), "a feed at another plane: {notes:?}");
    }
}
