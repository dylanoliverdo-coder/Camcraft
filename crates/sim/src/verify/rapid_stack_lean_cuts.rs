//! #9769: leaning-cut stock removal for law (d7) (`rapid_stack_lean`).
//!
//! Law (d7) builds `Rest` across the whole path, and `Rest` treats every cut as
//! an infinite upright column above its tip. When an earlier cut leaned, that
//! column cleared standing stock above the leaning cutter. This module keeps
//! upright cuts in `Rest` and models leaning cuts by the tilted volume their
//! flutes actually swept (cylinder plus ball tip when applicable), never
//! over-clearing standing metal above the tool.
//!
//! **Never more than the real cut.** What a cut clears here hides metal, so each
//! doubt makes it smaller. A piece of an arc or of a turn is one straight sweep
//! at one pose, less the farthest that the real tool can stand off it: the
//! sagitta of the chord, and the proven swing of the pose. Where the way between
//! the two ends is not known (a turn that a machine can make either way round,
//! an arc at the limit of its chords) the cut clears the tool at its two ends
//! alone. A cutter that is not known clears nothing.
//!
//! #9395: a tip that is no full ball (a bull nose, a point) is read from the convex
//! body of the flutes, where the whole tool stood or went straight at one pose, and
//! only for what the cylinders leave. The model excess is on the cut as it is on
//! the rapid: the same tool cut and goes back. The caller asks the tool without the
//! excess too, against the real cut, so the excess hides no wall that the real tool
//! meets.
//!
//! Provenance: our own swept-cylinder / swept-sphere coverage math for `Rest`
//! separation; no vendor material consulted.

use super::midpose::Pose;
use super::rapid_stack_lean::flutes::Flutes;
use super::rapid_stack_lean_sweep::Reading;
use super::types::{Mode, VerifyContext};
use super::upright::is_upright;

use crate::cl::{Move, MoveKind, Toolpath, normalize_axis};
use crate::geo2d::Point2;
use crate::geometry::Point3;

#[path = "rapid_stack_lean_piece.rs"]
mod piece;
use piece::{CutShape, Piece, pieces_of};

const MAX_GRID_CELLS: usize = 250_000;
/// The least height that the cuts must clear at a band, mm.
const GRAZE: f64 = 1e-9;

fn pose_is_upright(p: Pose) -> bool {
    p.is_none_or(|v| normalize_axis(v).is_some_and(|a| is_upright(&a)))
}

/// The first cut of `path` that leans.
pub(super) fn first_leaning_cut(path: &Toolpath, poses: &[(Pose, Pose)]) -> Option<usize> {
    let leans = |(m, &(p0, p1)): (&Move, &(Pose, Pose))| m.kind != MoveKind::Rapid && (!pose_is_upright(p0) || !pose_is_upright(p1));
    path.moves.iter().zip(poses).position(leans)
}

/// Returns a copy of `path` whose leaning cutting moves are marked `Rapid`
/// so `Rest` keeps only upright cuts (preserving move indices and `bodies`).
/// Returns `None` when no leaning cuts exist or in `Mode::Undercut`.
pub(super) fn upright_only_path(path: &Toolpath, poses: &[(Pose, Pose)], mode: Mode) -> Option<Toolpath> {
    if mode == Mode::Undercut {
        return None;
    }
    first_leaning_cut(path, poses)?;
    let mut copy = path.clone();
    for (m, &(p0, p1)) in copy.moves.iter_mut().zip(poses) {
        if m.kind != MoveKind::Rapid && (!pose_is_upright(p0) || !pose_is_upright(p1)) {
            m.kind = MoveKind::Rapid;
        }
    }
    Some(copy)
}

/// Spatial index of leaning cutting pieces in the path.
pub(super) struct LeaningCuts {
    pieces: Vec<Piece>,
    /// The flutes, where their tip is no full ball.
    tip: Option<Flutes>,
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<usize>>,
}

impl LeaningCuts {
    pub(super) fn empty() -> Self {
        Self { pieces: Vec::new(), tip: None, x0: 0.0, y0: 0.0, cell: 1.0, nx: 0, ny: 0, cells: Vec::new() }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// The first move whose cut clears metal.
    pub(super) fn first(&self) -> Option<usize> {
        self.pieces.first().map(|p| p.at)
    }

    /// The leaning cuts of `path`. Each clears a place only together with the `round` mm
    /// about it: 0 is the cut itself.
    pub(super) fn new(path: &Toolpath, poses: &[(Pose, Pose)], cx: &VerifyContext<'_>, round: f64) -> Self {
        let Some((shape, tip)) = CutShape::from_context(cx) else {
            return Self::empty();
        };
        let mut pieces = Vec::new();
        for (at, (m, &(p0, p1))) in path.moves.iter().zip(poses).enumerate() {
            if m.kind != MoveKind::Rapid && !(pose_is_upright(p0) && pose_is_upright(p1)) && m.is_finite() {
                pieces_of(at, m, (p0, p1), shape, round, cx.gouge_tol, &mut pieces);
            }
        }
        if pieces.is_empty() {
            return Self::empty();
        }
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for p in &pieces {
            min_x = min_x.min(p.min_x);
            max_x = max_x.max(p.max_x);
            min_y = min_y.min(p.min_y);
            max_y = max_y.max(p.max_y);
        }
        let (span_x, span_y) = ((max_x - min_x).max(1.0), (max_y - min_y).max(1.0));
        let mut cell = (shape.r * 2.0).max(2.0);
        while ((span_x / cell).ceil() as usize).saturating_mul((span_y / cell).ceil() as usize) > MAX_GRID_CELLS {
            cell *= 2.0;
        }
        let (nx, ny) = (((span_x / cell).ceil() as usize).max(1), ((span_y / cell).ceil() as usize).max(1));
        let mut cells = vec![Vec::new(); nx * ny];
        for (idx, p) in pieces.iter().enumerate() {
            // The cells that its outline can touch, row by row: the box of a long diagonal
            // cut holds many more.
            let place = |v: f64, from: f64, n: usize| (((v - from) / cell).floor().max(0.0) as usize).min(n - 1);
            for iy in place(p.min_y, min_y, ny)..=place(p.max_y, min_y, ny) {
                let y = min_y + iy as f64 * cell;
                let Some((lo, hi)) = p.x_range(y, y + cell) else { continue };
                for ix in place(lo.max(p.min_x), min_x, nx)..=place(hi.min(p.max_x), min_x, nx) {
                    cells[iy * nx + ix].push(idx);
                }
            }
        }
        Self { pieces, tip, x0: min_x, y0: min_y, cell, nx, ny, cells }
    }

    /// Returns `true` when earlier leaning cuts sweep clean every placed band
    /// segment below `standing_top` at `q`. Without a span the `fallback` is read. The
    /// `excess` is in the radius of the `spans`, and the cuts get it too.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn covers_bands(
        &self,
        q: Point2,
        at: usize,
        spans: impl Iterator<Item = (f64, f64)>,
        fallback: Option<(f64, f64)>,
        excess: f64,
        z_tol: f64,
        standing_top: f64,
    ) -> bool {
        let mut spans = spans.peekable();
        let fallback = fallback.filter(|_| spans.peek().is_none());
        let mut open = Vec::new();
        for (lo, hi) in spans.chain(fallback) {
            let (foot, hi) = (lo + z_tol, hi - z_tol);
            if !(foot.is_finite() && hi.is_finite()) {
                return false;
            }
            if foot - excess < standing_top {
                // A graze has no height: the cuts must go past it. Metal that only the
                // excess reaches is asked at the foot of the band.
                open.push((foot, hi.min(standing_top).max(foot + GRAZE)));
            }
        }
        let mut open = merged(open);
        if open.is_empty() {
            return true;
        }
        // A line meets the convex sweep of the flutes in one piece, so its two ends prove it.
        let in_tip = |&(lo, hi): &(f64, f64)| {
            let Some(tip) = &self.tip else { return false };
            let holds = |p: &Piece, z: f64| tip.sweep_holds((p.p0, p.p1), &p.a, Point3::new(q.x, q.y, z), excess);
            let mut cuts = self.at(q).iter().rev().filter_map(|&i| self.pieces.get(i));
            cuts.any(|p| p.whole && p.at < at && p.near(q, &[(lo, hi)]) && holds(p, lo) && holds(p, hi))
        };
        // The newest cuts first: a rapid mostly goes where its tool just cut. The inner
        // spans are cheap and never too large, so a point in open air ends in that round.
        for how in [Reading::Inner, Reading::Exact] {
            for piece in self.at(q).iter().rev().filter_map(|&i| self.pieces.get(i)) {
                if piece.at >= at || !piece.near(q, &open) {
                    continue;
                }
                for span in piece.spans(q, excess, how).into_iter().flatten() {
                    open = less(&open, span);
                }
                if open.is_empty() {
                    return true;
                }
            }
            if open.iter().all(in_tip) {
                return true;
            }
        }
        false
    }

    /// The pieces in the grid cell of `q`.
    fn at(&self, q: Point2) -> &[usize] {
        let (fx, fy) = ((q.x - self.x0) / self.cell, (q.y - self.y0) / self.cell);
        if !(fx >= 0.0 && fy >= 0.0 && fx < self.nx as f64 && fy < self.ny as f64) {
            return &[];
        }
        self.cells.get((fy as usize) * self.nx + (fx as usize)).map_or(&[], Vec::as_slice)
    }
}

/// `spans` in order, those that touch as one.
fn merged(mut spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in spans {
        match out.last_mut() {
            Some(l) if lo <= l.1 => l.1 = l.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// What is left of the heights `open` without `(lo, hi)`.
fn less(open: &[(f64, f64)], (lo, hi): (f64, f64)) -> Vec<(f64, f64)> {
    open.iter().flat_map(|&(a, b)| [(a, b.min(lo)), (a.max(hi), b)]).filter(|(a, b)| a < b).collect()
}

#[cfg(test)]
#[path = "rapid_stack_lean_cuts_tests.rs"]
mod tests;
