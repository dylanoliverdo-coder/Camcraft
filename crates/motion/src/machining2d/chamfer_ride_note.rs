//! User-facing edge notes for 2D Chamfer (#4668, #2635, #2930, #2634).
//! Provenance: our own plain-English note formatting over this crate's
//! chamfer ride regions; no vendor material.

use crate::geo2d::{Loop, Point2, Region};

use super::{near, seg, MATCH_SLACK};

pub(super) fn loop_point(l: &Loop) -> Option<Point2> {
    let pts = l.points();
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (b.x - a.x).hypot(b.y - a.y) > 1e-6 {
            return Some(Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5));
        }
    }
    pts.first().copied()
}

/// One plain-English note naming the edges ridden and the edges left
/// sharp or skipped, with one point on each edge (#4668, #2635, #2930).
#[must_use]
pub fn ride_note(ridden: &[Point2], sharp: &[Point2]) -> Option<String> {
    if ridden.is_empty() || sharp.is_empty() {
        return None;
    }
    let fmt = |pts: &[Point2]| {
        pts.iter()
            .map(|p| format!("X{:.3} Y{:.3}", p.x, p.y))
            .collect::<Vec<_>>()
            .join(", ")
    };
    Some(format!(
        "2D Chamfer: rides {}; leaves sharp {} uncut",
        fmt(ridden),
        fmt(sharp)
    ))
}

/// #2634: a no-pick chamfer on a part with no modelled chamfer breaks
/// every top edge (#303). The note names one point on each outline it
/// breaks; like [`ride_note`], the list has no cap.
pub(super) fn no_bevel_note(got: Region) -> (Region, Option<String>) {
    let pts: Vec<Point2> = got.loops().iter().filter_map(loop_point).collect();
    if pts.is_empty() {
        return (got, None);
    }
    let at = pts
        .iter()
        .map(|p| format!("X{:.3} Y{:.3}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(", ");
    let note = format!(
        "2D Chamfer: the part carries no modelled chamfer - breaks every top edge, on the outlines at {at}; pick the edges to break to leave some sharp"
    );
    (got, Some(note))
}

pub(super) fn ride_loops_note(got: &Region, sharp: &[Loop]) -> Option<String> {
    if sharp.is_empty() {
        return None;
    }
    let ridden: Vec<Point2> = got.loops().iter().filter_map(loop_point).collect();
    let skipped: Vec<Point2> = sharp.iter().filter_map(loop_point).collect();
    ride_note(&ridden, &skipped)
}

/// For picked edges that cover only part of a top loop, build a note
/// naming the covered edges ridden and the uncovered edges that stay
/// sharp (#2930, #4668).
#[must_use]
pub fn partial_loop_note(top: &Region, loops: &[Loop], runs: &[Vec<Point2>]) -> Option<String> {
    let mut ridden = Vec::new();
    let mut sharp = Vec::new();
    for l in top.loops() {
        let pts = l.points();
        let n = pts.len();
        let mut loop_ridden = Vec::new();
        let mut loop_sharp = Vec::new();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            if (b.x - a.x).hypot(b.y - a.y) <= 1e-6 {
                continue;
            }
            let m = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
            let covered = loops.iter().any(|lp| near(m, lp.points()) <= MATCH_SLACK)
                || runs.iter().any(|r| r.windows(2).any(|w| seg(m, w[0], w[1]) <= MATCH_SLACK));
            if covered {
                loop_ridden.push(m);
            } else {
                loop_sharp.push(m);
            }
        }
        if !loop_ridden.is_empty() && !loop_sharp.is_empty() {
            ridden.extend(loop_ridden);
            sharp.extend(loop_sharp);
        }
    }
    ride_note(&ridden, &sharp)
}
