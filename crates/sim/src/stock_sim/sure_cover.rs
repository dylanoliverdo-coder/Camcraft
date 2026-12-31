//! Issue #9581: what the moves of a program surely cut, read at any square and not at the cells of a grid. Provenance: our own derivation from the sure cut of `sure.rs` (the triangle inequality on a disc that follows a line or an arc); no vendor material consulted.
//!
//! A flat disc of radius `rho` that follows a path cuts each point within `rho`
//! of the path. So a square whose corners are `hd` from its centre is cut as a
//! whole when its centre is within `rho - hd` of the path. The distance to a line
//! and to an arc is exact, so no chord makes the disc smaller here. Only the
//! part of a move where the disc is at or under the asked height counts.

use super::cut::SimOp;
use super::dexel_arc::ArcSweep;
use super::sure::discs;
use crate::cl::{Move, MoveKind, is_vertical};
use crate::geo2d::{Point2, point_segment_distance};

/// The moves that share one box of the index.
const RUN: usize = 64;
/// Float noise of a distance (mm).
const SLACK: f64 = 1e-9;
/// Metal thinner than this at the rim of a cut is none (mm): the cut ends at the side of the stock.
const FLUSH: f64 = 1e-6;

/// The sure cuts of some operations, with a coarse index over their moves.
pub(crate) struct SureCuts<'a>(Vec<Op<'a>>);

struct Op<'a> {
    moves: &'a [Move],
    /// The flat discs of the tool: radius, and height over the tip.
    discs: Vec<(f64, f64)>,
    /// The box of each [`RUN`] of moves: x0, x1, y0, y1, and the lowest tip.
    runs: Vec<[f64; 5]>,
}

/// The part of one move where one disc is deep enough, seen from +Z.
pub(crate) struct Way {
    track: Track,
    rho: f64,
}

enum Track {
    Line(Point2, Point2),
    Arc { sweep: ArcSweep, from: f64, to: f64 },
}

impl<'a> SureCuts<'a> {
    pub(crate) fn of(ops: &[SimOp<'a>]) -> Self {
        Self(ops.iter().map(|op| Op { moves: op.moves, discs: discs(op), runs: op.moves.chunks(RUN).map(box_of).collect() }).collect())
    }

    /// Each way of a disc at or under the height `tip` that comes nearer to `c`
    /// than `r`. Of each operation only the first `count` moves are read.
    pub(crate) fn near(&self, c: Point2, r: f64, tip: f64, count: usize) -> Vec<Way> {
        let mut out = Vec::new();
        for op in &self.0 {
            let widest = op.discs.iter().map(|d| d.0).fold(0.0, f64::max);
            let far = r + widest;
            let moves = op.moves.get(..count).unwrap_or(op.moves);
            for (run, [x0, x1, y0, y1, low]) in moves.chunks(RUN).zip(&op.runs) {
                if *low > tip || c.x < x0 - far || c.x > x1 + far || c.y < y0 - far || c.y > y1 + far {
                    continue;
                }
                for m in run.iter().filter(|m| cuts(m)) {
                    let ways = op.discs.iter().filter_map(|&(rho, rise)| Some(Way { track: track(m, tip - rise)?, rho }));
                    out.extend(ways.filter(|w| w.meets(c, r)));
                }
            }
        }
        out
    }
}

/// Whether this read knows the cut of `m`: an upright tool on a line or on an arc
/// in XY. A move left out only keeps stock.
fn cuts(m: &Move) -> bool {
    m.kind != MoveKind::Rapid && m.is_finite() && m.rotary.is_none() && m.axis.is_none_or(|a| is_vertical(&a)) && m.arc.is_none_or(|a| a.plane.is_xy())
}

fn box_of(run: &[Move]) -> [f64; 5] {
    run.iter().filter(|m| cuts(m)).fold([f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY], |b, m| {
        let (x0, x1, y0, y1) = match m.arc.and_then(|arc| ArcSweep::of(m, arc)) {
            Some(s) => s.bbox(),
            None => (m.from.x.min(m.to.x), m.from.x.max(m.to.x), m.from.y.min(m.to.y), m.from.y.max(m.to.y)),
        };
        [b[0].min(x0), b[1].max(x1), b[2].min(y0), b[3].max(y1), b[4].min(m.from.z).min(m.to.z)]
    })
}

/// The part of `m` with its tip at or under `z`: Z is linear along a line and
/// along an arc.
fn track(m: &Move, z: f64) -> Option<Track> {
    let (a, b) = (m.from, m.to);
    let (from, to) = match (a.z <= z, b.z <= z) {
        (true, true) => (0.0, 1.0),
        (false, false) => return None,
        (first, _) => {
            let t = ((z - a.z) / (b.z - a.z)).clamp(0.0, 1.0);
            if first { (0.0, t) } else { (t, 1.0) }
        }
    };
    if let Some(sweep) = m.arc.and_then(|arc| ArcSweep::of(m, arc)) {
        let (from, to) = (from * sweep.span, to * sweep.span);
        return Some(Track::Arc { sweep, from, to });
    }
    let at = |t: f64| Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    Some(Track::Line(at(from), at(to)))
}

impl Way {
    fn distance(&self, p: Point2) -> f64 {
        match &self.track {
            Track::Line(a, b) => point_segment_distance(p, *a, *b),
            Track::Arc { sweep: s, from, to } => {
                let (dx, dy) = (p.x - s.ox, p.y - s.oy);
                let along = (s.dir * (dy.atan2(dx) - s.a0)).rem_euclid(std::f64::consts::TAU);
                if (*from..=*to).contains(&along) {
                    return (dx.hypot(dy) - s.rad).abs();
                }
                let end = |tau: f64| {
                    let (sin, cos) = (s.a0 + s.dir * tau).sin_cos();
                    (s.rad * cos - dx).hypot(s.rad * sin - dy)
                };
                end(*from).min(end(*to))
            }
        }
    }

    /// Whether this way cuts all of the disc of radius `hd` about `p`.
    pub(crate) fn covers(&self, p: Point2, hd: f64) -> bool {
        self.distance(p) + hd <= self.rho + SLACK
    }

    /// Whether a straight way cuts the hull of `points`: the area that it cuts has no hollow side. An arc says no.
    pub(crate) fn covers_hull(&self, points: &[Point2]) -> bool {
        matches!(self.track, Track::Line(..)) && points.iter().all(|p| self.distance(*p) <= self.rho + FLUSH)
    }

    /// Whether it cuts a part of that disc.
    pub(crate) fn meets(&self, p: Point2, hd: f64) -> bool {
        self.distance(p) < self.rho + hd
    }
}

#[cfg(test)]
#[path = "sure_cover_tests.rs"]
mod tests;
