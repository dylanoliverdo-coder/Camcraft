//! The exit half of the Rotary Flow emitter (#6323): the stock radius
//! the exit feeds past, and the exit itself - a feed out along the last
//! radial, past the stated stock (or all the way to clearance), then a
//! rapid to clearance.
//!
//! Provenance: moved without a change of behaviour from
//! `rotary_flow_emit.rs` (#6356), to keep that file under 400 lines
//! once #6335 merged; the exit law is our own (#6323).

use crate::cl::MoveKind;
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::super::retip::tip_of;
use super::super::rotary_flow_frame::{cyl_of, station};
use super::Emitter;

impl Emitter<'_> {
    /// The stock radius the exit feeds past (#6323); non-finite reads
    /// as none stated.
    pub(in crate::multiaxis) fn with_stock(mut self, stock: Option<f64>) -> Self {
        self.stock = stock.filter(|s| s.is_finite());
        self
    }

    /// The cylinder the exit feeds out to: the stock radius plus a tool
    /// diameter, never past clearance; clearance with no stock stated.
    pub(in crate::multiaxis) fn exit_out(&self) -> f64 {
        self.stock.map_or(self.clear, |s| (s + 2.0 * self.r).min(self.clear))
    }

    /// The program's exit off a band (#6323): the last centre stands on
    /// the finished skin under stock never cut there, so the tool feeds
    /// out along the last radial ([`retract`](Self::retract)) to the
    /// stock radius plus a tool diameter (the ball, tilted flute disc
    /// too, clears it by a radius), then rapids to clearance. No stock
    /// stated: the feed runs all the way to clearance, never a rapid
    /// guessed clear of material it cannot see.
    pub(in crate::multiaxis) fn exit(&mut self, last: Point3) -> Result<(), GenError> {
        let out = self.exit_out();
        let (v, th, at) = cyl_of(self.ax, self.basis, last);
        if at.is_none_or(|rho| rho < out) {
            self.retract(last, out)?;
            if out >= self.clear {
                return Ok(());
            }
        }
        let top = station(self.ax, self.basis, th, v, self.clear);
        let pose = self.air_pose(top);
        let tip = tip_of(top, pose, self.r);
        {
            let b = self.b()?;
            b.set_axis(pose);
            b.push(MoveKind::Rapid, tip, None);
        }
        self.held = pose.or(self.held);
        Ok(())
    }
}
