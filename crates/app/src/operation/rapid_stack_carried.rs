//! The true shape of a carried stock, as [`super::judge`] reads it (#9001, #10002). Our own reading of a stock that a setup takes from the one before it; no vendor material consulted.

use super::super::contour_stock;
use super::super::material::FOOTPRINT_SAMPLES;
use crate::geo2d::Region;
use crate::geometry::{Triangle, slice};
use crate::verify;

/// The solids that a carried stock is inside of, and the largest distance that
/// a true stock stands past its mesh.
pub(in crate::operation) struct Carried {
    pub(in crate::operation) solids: Vec<Vec<Triangle>>,
    pub(in crate::operation) error: f64,
}

impl Carried {
    /// For the setup of `op_name`; `None` when no stock is carried, or when the
    /// shape or the mesh error of one of its stocks is not known. Then the box
    /// round the stock stands.
    pub(in crate::operation) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>) -> Option<Self> {
        let stocks = crate::rest::carried_solids(world, op_name, setup).ok().flatten()?;
        let mut error = 0.0_f64;
        for (setup, _) in &stocks {
            error = error.max(contour_stock::allowance(world, setup.as_deref())?);
        }
        Some(Self { solids: stocks.into_iter().map(|(_, facets)| facets).collect(), error })
    }

    /// The same in the frame of a 3+2 plane.
    pub(in crate::operation) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        Self { solids: self.solids.iter().map(|s| frame.local_facets(s)).collect(), error: self.error }
    }

    /// The one solid with its outline and its mesh error, where it is closed. `None` for two
    /// solids or more, and where it has no outline.
    pub(super) fn one_solid(&self) -> Option<(&[Triangle], Region, f64)> {
        let [solid] = self.solids.as_slice() else { return None };
        if !verify::closed_solids(&self.solids) {
            return None;
        }
        let outline = slice::project(solid, FOOTPRINT_SAMPLES).ok().filter(|r| !r.is_empty())?;
        Some((solid, outline, self.error))
    }
}
