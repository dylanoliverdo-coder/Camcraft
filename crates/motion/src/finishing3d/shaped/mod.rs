//! #1531: Z-level contours for flat and bull-nose cutters, the
//! Waterline pattern of 3D Finish for those tools ([`shaped_waterline`]).
//!
//! The levels are planned on the mesh the operation reads, and the
//! verdict judges the path against that mesh, as ball Waterline does. A
//! mesh may stand inside the true surface by its chord error, so a path
//! clear of the mesh may stand that far into the CAD.
//!
//! Provenance: Minkowski sums of convex cutter parts with a solid are
//! textbook geometry. The split in [`contact`] is our own derivation. No vendor material consulted.
//!
//! ## The laws here
//!
//! - **Every scheduled level is cut as whole loops.** Slope never trims
//!   a loop, so shallow ground between levels keeps its step marks.
//! - **Touching is not cutting.** A level that only touches a flat face
//!   from above has no loop around that face. A floor on a level is cut
//!   along its walls, not around the whole floor.
//! - **A lost loop must show.** Each level counts its loops with and
//!   without the pad, and the loops it keeps ([`Level::agrees`]).
//!   **The count can't show one kind.** A face more than about 1e-6
//!   over a level is material there, so the level goes around the
//!   outside of it. If that face was meant to be on the level, the loops
//!   around the walls that stand on it are lost, and all three counts
//!   still agree. This leaves stock, and doesn't gouge. A small error in
//!   a mesh's heights is enough. There is no allowance for it yet, and a
//!   larger `EVENT_LIFT` would cut that much deeper.

mod contact;
mod emit;
#[cfg(test)]
mod emit_tests;
mod job;
mod merge;
#[cfg(test)]
mod merge_tests;
mod outline;
#[cfg(test)]
mod scan_tests;
#[cfg(test)]
mod tests;

use crate::cl::lattice;
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;
use crate::machining2d::{cut_levels_under, GenError};

use contact::CONTACT_PAD;
pub(crate) use emit::{emit, work_top, ShapedMotion};
pub use job::{shaped_waterline, ShapedWaterline, TRAVEL_MARGIN};

/// The most levels in one schedule, as in the ball ladder.
const MAX_LEVELS: usize = 8192;

/// Loops of less area (mm^2) than this are not cut. They are counted.
const MIN_LOOP_AREA: f64 = 1e-6;

/// An upright flat (`corner` 0) or bull-nose cutter. `flute` is the
/// cutting length above the tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShapedTool {
    pub(crate) diameter: f64,
    pub(crate) corner: f64,
    pub(crate) flute: f64,
}

impl ShapedTool {
    pub(crate) fn radius(&self) -> f64 {
        self.diameter * 0.5
    }

    /// The radius of the flat bottom.
    fn core(&self) -> f64 {
        self.radius() - self.corner
    }

    fn validate(&self) -> Result<(), GenError> {
        let finite = self.diameter.is_finite() && self.corner.is_finite() && self.flute.is_finite();
        if !(finite && self.corner >= 0.0 && self.corner < self.radius() && self.flute > 0.0) {
            return Err(GenError::Invalid(
                "shaped waterline needs a flat or bull-nose tool with a corner smaller than its radius".into(),
            ));
        }
        if self.flute < self.corner {
            return Err(GenError::Invalid(
                "shaped waterline needs a flute at least as long as the corner radius".into(),
            ));
        }
        Ok(())
    }
}

/// The tip heights of one operation, top down, with both ends included.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schedule {
    tips: Vec<f64>,
}

impl Schedule {
    pub(crate) fn new(top: f64, bottom: f64, stepdown: f64) -> Result<Self, GenError> {
        let span = top - bottom;
        if !(span.is_finite() && span > 0.0 && stepdown.is_finite() && stepdown > 0.0) {
            return Err(GenError::Invalid(
                "shaped waterline needs Top above Bottom and a positive stepdown".into(),
            ));
        }
        if span / stepdown > MAX_LEVELS as f64 {
            return Err(GenError::Invalid(format!("shaped waterline needs more than {MAX_LEVELS} levels")));
        }
        // Stock is stated over Top, so Top itself is a level. Whether it
        // cuts is the contact region's answer, not the schedule's.
        let mut tips = cut_levels_under(top, Some(f64::INFINITY), bottom, stepdown)?;
        // The ladder subtracts step by step. The lattice removes that
        // drift, so a floor at a level's height reads as equal to it.
        for z in &mut tips {
            *z = lattice(*z);
        }
        if tips.len() > MAX_LEVELS {
            return Err(GenError::Invalid(format!("shaped waterline needs more than {MAX_LEVELS} levels")));
        }
        Ok(Self { tips })
    }

    pub(crate) fn tips(&self) -> &[f64] {
        &self.tips
    }

}

/// Outer loops and holes of one region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LoopCount {
    pub(crate) outer: usize,
    pub(crate) holes: usize,
}

impl LoopCount {
    fn of(region: &Region) -> Self {
        let outer = region.loops().iter().filter(|l| l.is_ccw()).count();
        Self { outer, holes: region.loops().len() - outer }
    }
}

/// One closed contour of tool centres, in the stored order: material
/// on the left, so an outer loop is CCW and a hole is CW.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Contour {
    pub(crate) points: Vec<Point2>,
    pub(crate) hole: bool,
}

/// One level of the plan. `bare` is the count for the region with no
/// pad. `padded` is the count for the region that is cut. The bare
/// region is built from chords inside the true one, apart from lattice
/// rounding and the section's nudge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    pub(crate) tip: f64,
    pub(crate) bare: LoopCount,
    pub(crate) padded: LoopCount,
    pub(crate) contours: Vec<Contour>,
}

impl Level {
    pub(crate) fn kept(&self) -> LoopCount {
        let holes = self.contours.iter().filter(|c| c.hole).count();
        LoopCount { outer: self.contours.len() - holes, holes }
    }

    /// False when the pad opened or closed a loop, or when a loop was
    /// too small to keep. The level then needs a closer look.
    ///
    /// Equal counts are not a proof: one loop can open as another
    /// closes, and both regions read the same section. A face just over
    /// the level can also hide a lost loop (the module doc has that
    /// limit). An independent count has to check them.
    pub(crate) fn agrees(&self) -> bool {
        self.bare == self.padded && self.padded == self.kept()
    }
}

/// The contours at every scheduled level, over the whole model.
pub(crate) fn plan(
    facets: &[Triangle],
    tool: &ShapedTool,
    schedule: &Schedule,
) -> Result<Vec<Level>, GenError> {
    tool.validate()?;
    if facets.is_empty() {
        return Err(GenError::Empty("model has no facets".into()));
    }
    if facets.iter().any(|f| !(f.a.is_finite() && f.b.is_finite() && f.c.is_finite())) {
        return Err(GenError::Invalid("model has a non-finite facet".into()));
    }
    let scan = contact::Scan::new(tool);
    schedule.tips().iter().map(|&tip| level(&scan, facets, tip)).collect()
}

fn level(scan: &contact::Scan, facets: &[Triangle], tip: f64) -> Result<Level, GenError> {
    let parts = scan.parts(facets, tip)?;
    let bare = LoopCount::of(&parts.grown(0.0)?);
    let region = parts.grown(CONTACT_PAD)?;
    let mut contours: Vec<Contour> = region
        .without_slivers(MIN_LOOP_AREA)
        .loops()
        .iter()
        .map(|l| Contour { points: l.points().to_vec(), hole: !l.is_ccw() })
        .collect();
    // Outer loops first. The sort is stable, so each kind keeps the
    // region's order.
    contours.sort_by_key(|c| c.hole);
    Ok(Level { tip, bare, padded: LoopCount::of(&region), contours })
}
