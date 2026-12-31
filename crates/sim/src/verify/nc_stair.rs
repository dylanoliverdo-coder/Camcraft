//! Cumulative tracking of a stair of tiny straight/steep descending feeds and
//! level treads (#8729), kept beside `PlungeChain`'s straight and steep-feed
//! rules so it only adds unjudged findings and never alters `main`'s verdicts.
//! Provenance: machine-tool ramp limits (`PlungeChain::RAMP_LIMIT_DEG`), read
//! on CamCraft's dexel stock model (`nc_plunge`); no vendor material.

use super::nc_plunge::{disc_top, steep_step, PlungeTool, STEEP, STRAIGHT};
use super::{Cutter, Dexel, Move, Point2};
use crate::cl::MoveKind;

/// A stair of tiny descending feeds (`down <= tol`) and level treads
/// (`down == 0.0`) whose sum is steeper than `PlungeChain::RAMP_LIMIT_DEG`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct StairRun {
    named: bool,
    has_tread: bool,
    run: usize,
    down: f64,
    lateral: f64,
    surface: Option<f64>,
}

impl StairRun {
    /// Update the stair accumulator for the next move `m`.
    pub(super) fn step(&mut self, m: &Move, tol: f64) {
        let down = m.from.z - m.to.z;
        let lat = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        let level = down == 0.0 && lat > 0.0 && m.arc.is_none() && m.kind != MoveKind::Rapid;
        let tread = level && self.run > 0 && self.down > 0.0 && self.lateral + lat < STEEP * self.down;
        let tiny_steep = down <= tol && steep_step(m);
        if tread || tiny_steep {
            self.run += 1;
            self.down += down;
            self.lateral += lat;
            self.has_tread |= tread;
        } else {
            *self = Self::default();
        }
    }

    /// The index of the first move of the open stair run, or `None` when none is open.
    pub(super) fn start(&self, at: usize) -> Option<usize> {
        self.run.checked_sub(1).map(|before| at.saturating_sub(before))
    }

    /// Record the stock top under the stair before any straight-hole flush cuts
    /// earlier steps away. Uses zero tolerance slack so micron steps see the surface.
    pub(super) fn read_surface(
        &mut self,
        dex: &mut Dexel,
        m: &Move,
        cutter: &Cutter,
        tool: &PlungeTool,
        tol: f64,
        flush: Option<impl FnOnce(&mut Dexel)>,
    ) -> bool {
        if tool.center_cutting || self.surface.is_some() || self.named || m.from.z - m.to.z > tol {
            return false;
        }
        let d = if tool.center_only { 0.0 } else { (cutter.radius - tol.max(dex.cell * 0.25)).max(0.0) };
        let q = Point2::new(m.to.x, m.to.y);
        let Some(mut top) = disc_top(dex, q, m.to.z, d, cutter, 0.0) else {
            return false;
        };
        let flushed = flush.map(|flush| flush(dex)).is_some();
        if flushed {
            let Some(after) = disc_top(dex, q, m.to.z, d, cutter, 0.0) else { return true };
            top = after;
        }
        self.surface = Some(m.from.z.min(top));
        flushed
    }

    /// Whether the descending move `m` completes an unjudged steep stair into stock.
    /// Fires only on a descending move (`m.from.z > m.to.z`), never on a level tread.
    pub(super) fn check(&mut self, m: &Move, tool: &PlungeTool, tol: f64) -> bool {
        if tool.center_cutting || self.named || !self.has_tread || m.from.z <= m.to.z {
            return false;
        }
        let cum_steep =
            self.down > tol && self.lateral > tol.max(STRAIGHT * self.down) && self.lateral < STEEP * self.down;
        if cum_steep && self.surface.is_some_and(|top| top.is_nan() || top - m.to.z > tol) {
            self.named = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
#[path = "nc_stair_tests.rs"]
mod tests;
