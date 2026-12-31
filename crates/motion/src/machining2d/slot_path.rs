//! A slot's curved centerline (#2912): one open chain of lines and
//! tangent arcs in XY. It gives the walk, the offset rows of a slot of a
//! given width along it, and the bend law: no sharp corner, and no bend
//! tighter than the slot's half-width (the inside wall would fold).
//!
//! Provenance: our own plane geometry - the offset of a line moves it
//! along its normal, the offset of a circular arc keeps its centre and
//! changes its radius, and the chord sagitta `s = r (1 - cos(t / 2))`
//! sets the sample step; no vendor material consulted.

use std::f64::consts::{PI, TAU};

use crate::geo2d::Point2;

use super::face::GenError;

/// The largest turn between two pieces that still reads as tangent,
/// rad (half a degree). A larger turn is a sharp corner.
pub const CORNER_TOL: f64 = 0.5 * PI / 180.0;
/// The widest gap between two pieces that still reads as one chain, mm.
pub const JOIN_TOL: f64 = 0.01;
/// The chord sag of a sampled piece, mm: a hundredth of the slot fit
/// tolerance, under the CL resolution of 1 um.
pub const PATH_SAG: f64 = 1e-4;
/// How far a bend may be tighter than the slot's half-width and still
/// pass, mm (the slot room's fit tolerance).
const BEND_TOL: f64 = 0.01;

/// One piece of a centerline, in walk direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CenterPiece {
    Line { a: Point2, b: Point2 },
    /// Centre `c`, radius `r`, start angle `start` (rad) and signed
    /// sweep `sweep` (rad, positive is counterclockwise).
    Arc { c: Point2, r: f64, start: f64, sweep: f64 },
}

fn add(p: Point2, v: Point2, s: f64) -> Point2 {
    Point2::new(p.x + v.x * s, p.y + v.y * s)
}

fn dist(p: Point2, q: Point2) -> f64 {
    (q.x - p.x).hypot(q.y - p.y)
}

fn polar(c: Point2, r: f64, t: f64) -> Point2 {
    Point2::new(c.x + r * t.cos(), c.y + r * t.sin())
}

/// The angle step of chords of radius `r` that sag at most `sag`.
fn step(r: f64, sag: f64) -> f64 {
    if r <= sag {
        return PI / 2.0;
    }
    (2.0 * (1.0 - sag / r).acos()).clamp(1e-4, PI / 2.0)
}

impl CenterPiece {
    #[must_use]
    pub fn first_point(&self) -> Point2 {
        match *self {
            CenterPiece::Line { a, .. } => a,
            CenterPiece::Arc { c, r, start, .. } => polar(c, r, start),
        }
    }

    #[must_use]
    pub fn last_point(&self) -> Point2 {
        match *self {
            CenterPiece::Line { b, .. } => b,
            CenterPiece::Arc { c, r, start, sweep } => polar(c, r, start + sweep),
        }
    }

    /// The unit walk direction at the start (`end = false`) or the end.
    fn tangent(&self, end: bool) -> Point2 {
        match *self {
            CenterPiece::Line { a, b } => {
                let l = dist(a, b);
                Point2::new((b.x - a.x) / l, (b.y - a.y) / l)
            }
            CenterPiece::Arc { start, sweep, .. } => {
                let t = if end { start + sweep } else { start };
                let s = sweep.signum();
                Point2::new(-t.sin() * s, t.cos() * s)
            }
        }
    }

    fn finite(&self) -> bool {
        let ok = |p: Point2| p.x.is_finite() && p.y.is_finite();
        match *self {
            CenterPiece::Line { a, b } => ok(a) && ok(b) && dist(a, b) > 1e-9,
            CenterPiece::Arc { c, r, start, sweep } => {
                ok(c) && r.is_finite() && r > 1e-9 && start.is_finite() && sweep.is_finite() && sweep != 0.0 && sweep.abs() <= TAU
            }
        }
    }

    /// The piece moved `d` to the left of its walk, sampled at `sag`,
    /// from its start to its end. An arc's offset radius must stay
    /// positive (the bend law sees to that).
    fn offset(&self, d: f64, sag: f64) -> Vec<Point2> {
        match *self {
            CenterPiece::Line { a, b } => {
                let t = self.tangent(false);
                let n = Point2::new(-t.y, t.x);
                vec![add(a, n, d), add(b, n, d)]
            }
            CenterPiece::Arc { c, r, start, sweep } => {
                // Left of a counterclockwise walk is toward the centre.
                let ro = r - d * sweep.signum();
                let k = (sweep.abs() / step(ro.abs(), sag)).ceil().max(1.0) as usize;
                (0..=k).map(|i| polar(c, ro, start + sweep * i as f64 / k as f64)).collect()
            }
        }
    }

    fn rotated(&self, origin: Point2, ang: f64) -> CenterPiece {
        let (s, co) = ang.sin_cos();
        let rot = |p: Point2| {
            let (x, y) = (p.x - origin.x, p.y - origin.y);
            Point2::new(origin.x + x * co - y * s, origin.y + x * s + y * co)
        };
        match *self {
            CenterPiece::Line { a, b } => CenterPiece::Line { a: rot(a), b: rot(b) },
            CenterPiece::Arc { c, r, start, sweep } => CenterPiece::Arc { c: rot(c), r, start: start + ang, sweep },
        }
    }

    fn reversed(&self) -> CenterPiece {
        match *self {
            CenterPiece::Line { a, b } => CenterPiece::Line { a: b, b: a },
            CenterPiece::Arc { c, r, start, sweep } => CenterPiece::Arc { c, r, start: start + sweep, sweep: -sweep },
        }
    }
}

/// An open centerline of lines and tangent arcs, checked for finite
/// pieces, joined ends and no sharp corner.
#[derive(Clone, Debug, PartialEq)]
pub struct CenterPath {
    pieces: Vec<CenterPiece>,
}

impl CenterPath {
    /// # Errors
    /// No piece, a degenerate or non-finite piece, a gap wider than
    /// [`JOIN_TOL`], or a sharp corner (a turn over [`CORNER_TOL`]).
    pub fn new(pieces: Vec<CenterPiece>) -> Result<CenterPath, GenError> {
        if pieces.is_empty() || !pieces.iter().all(CenterPiece::finite) {
            return Err(GenError::Invalid("the picked centerline has no usable line or arc".into()));
        }
        for w in pieces.windows(2) {
            let (p, q) = (w[0].last_point(), w[1].first_point());
            let gap = dist(p, q);
            if gap.is_nan() || gap > JOIN_TOL {
                return Err(GenError::Invalid(format!(
                    "the picked centerline has a {gap:.3} mm gap at ({:.3}, {:.3}) - join the chain in the drawing",
                    p.x, p.y
                )));
            }
            let (t0, t1) = (w[0].tangent(true), w[1].tangent(false));
            let turn = (t0.x * t1.y - t0.y * t1.x).atan2(t0.x * t1.x + t0.y * t1.y).abs();
            if turn.is_nan() || turn > CORNER_TOL {
                return Err(GenError::Invalid(format!(
                    "the picked centerline has a sharp corner of {:.1} deg at ({:.3}, {:.3}) - a slot follows a smooth centerline; round the corner with a tangent arc in the drawing, or cut each straight leg as its own slot",
                    turn.to_degrees(),
                    p.x,
                    p.y
                )));
            }
        }
        Ok(CenterPath { pieces })
    }

    #[must_use]
    pub fn pieces(&self) -> &[CenterPiece] {
        &self.pieces
    }

    /// The first and the last point of the walk.
    #[must_use]
    pub fn ends(&self) -> (Point2, Point2) {
        let first = self.pieces.first().map_or(Point2::new(0.0, 0.0), CenterPiece::first_point);
        let last = self.pieces.last().map_or(first, CenterPiece::last_point);
        (first, last)
    }

    /// The unit walk direction at the start (`end = false`) or the end.
    #[must_use]
    pub fn tangent(&self, end: bool) -> Point2 {
        let piece = if end { self.pieces.last() } else { self.pieces.first() };
        piece.map_or(Point2::new(1.0, 0.0), |p| p.tangent(end))
    }

    /// The length of the walk, mm.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.pieces
            .iter()
            .map(|p| match *p {
                CenterPiece::Line { a, b } => dist(a, b),
                CenterPiece::Arc { r, sweep, .. } => r * sweep.abs(),
            })
            .sum()
    }

    /// The tightest arc: its radius and its mid point.
    #[must_use]
    pub fn tightest(&self) -> Option<(f64, Point2)> {
        self.pieces
            .iter()
            .filter_map(|p| match *p {
                CenterPiece::Arc { c, r, start, sweep } => Some((r, polar(c, r, start + 0.5 * sweep))),
                CenterPiece::Line { .. } => None,
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))
    }

    /// The bend law: a slot of `width` follows this centerline only when
    /// no arc is tighter than the half-width. `Err` holds the reason.
    ///
    /// # Errors
    /// A bend tighter than `width / 2` (less [`BEND_TOL`]).
    pub fn bend_law(&self, width: f64) -> Result<(), String> {
        let Some((r, at)) = self.tightest() else {
            return Ok(());
        };
        // A NaN on either side refuses.
        let holds = r + BEND_TOL >= 0.5 * width;
        if holds {
            return Ok(());
        }
        Err(format!(
            "the picked centerline bends at a radius of {r:.3} mm near ({:.3}, {:.3}), tighter than the {:.3} mm half-width of the slot, so the inside wall would fold - make the slot {:.3} mm wide or less, or draw a wider bend",
            at.x,
            at.y,
            0.5 * width,
            2.0 * r
        ))
    }

    /// The walk, sampled at `sag`, without repeated joints.
    #[must_use]
    pub fn sample(&self, sag: f64) -> Vec<Point2> {
        self.row(0.0, sag)
    }

    /// The walk moved `d` to the left, sampled at `sag`, from the first
    /// end to the last. A joint inside the tolerances adds no point
    /// closer than 1 nm to the one before it.
    #[must_use]
    pub fn row(&self, d: f64, sag: f64) -> Vec<Point2> {
        let mut out: Vec<Point2> = Vec::new();
        for p in &self.pieces {
            for q in p.offset(d, sag) {
                if out.last().is_none_or(|&l| dist(l, q) > 1e-9) {
                    out.push(q);
                }
            }
        }
        out
    }

    /// The same centerline, turned `ang` rad about `origin`.
    #[must_use]
    pub fn rotated(&self, origin: Point2, ang: f64) -> CenterPath {
        CenterPath { pieces: self.pieces.iter().map(|p| p.rotated(origin, ang)).collect() }
    }

    /// The same centerline, walked from the last end to the first.
    #[must_use]
    pub fn reversed(&self) -> CenterPath {
        CenterPath { pieces: self.pieces.iter().rev().map(CenterPiece::reversed).collect() }
    }
}

#[cfg(test)]
#[path = "slot_path_tests.rs"]
mod tests;
