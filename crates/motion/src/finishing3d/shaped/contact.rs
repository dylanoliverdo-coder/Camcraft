//! #1531: where a flat or bull-nose cutter's axis may not go at
//! one tip height.
//!
//! Provenance: the Minkowski sum of a torus corner as a ball swept over
//! a disc is textbook geometry. The split below is our own derivation.
//! No vendor material consulted.
//!
//! ## The law
//!
//! Let `R` be the radius, `c` the corner radius and `T` the tip height.
//! At the height `h` over the tip, the cutter's radius is
//! `(R - c) + sqrt(c^2 - (c - h)^2)` up to `c`, and `R` above that. So:
//!
//! - **The corner** is the lower half of a ball of radius `c` centred
//!   at `T + c`, swept over a disc of radius `R - c`. The ball scan
//!   ([`outlines_within`]) gives each facet's outline. Their union
//!   ([`union_outlines`]) is the ball's region. Growing it by `R - c`
//!   gives the corner's.
//! - **The flank** has the full radius, so it is the material over
//!   `T + c` ([`material_above`]), grown by `R`.
//!
//! The union of the two is exact. The scan reads only the surface. If
//! the lower half-ball meets the solid but not its surface, that half
//! is all inside the solid, so its centre is under the flank's region.
//! The ball's upper half is narrower than the flank, which covers it.
//! That is also why facets wholly above `T + c` can be skipped.
//!
//! The cutter never gets narrower going up, and the flank has no top
//! here, so a tip at any height above `T` is clear wherever `T` is. A
//! vertical plunge to the contour is therefore clear of the model. This
//! says nothing about stock, fixtures or the holder.
//!
//! ## The errors
//!
//! The scan and the round joins use chords inside the true curve. In XY
//! the planned region can fall short of the true one by at most:
//!
//! | Term | mm |
//! |---|---|
//! | the scan's edge chords, [`SCAN_CHORD`] | 0.0001 |
//! | the round joins, [`ARC_TOL`] | 0.0002 |
//! | rounding, an allowance ([`ROUNDING`]) | 0.000092 |
//! | together | 0.000392 |
//!
//! [`CONTACT_PAD`] is 0.0005, so 0.000108 is left. A gouge is never
//! deeper than the XY error that caused it.
//!
//! - **The first two rows are bounds.** Each facet's edges are scanned
//!   separately, so they cover long shallow edges, the points where an
//!   ellipse meets an end's circle, and a vertex whose tangents turn by
//!   less than one direction step. The ball paths' own scan
//!   (`level_region`) covers none of these: its chords can reach 0.006.
//! - **The last row is not.** It allows 3 nm for each union and 0.75 nm
//!   for each set of points rounded to the lattice. On the corner's
//!   longest chain there are 30 unions: 2 on each outline alone, up to
//!   [`MAX_STAGES`] merge stages, 1 in the growth and 1 with the flank.
//!   Two sets of points are rounded, the outline's and the growth's.
//!   Together that is 30 x 3 + 2 x 0.75 = 91.5 nm. The flank's chain is
//!   shorter, and has no scan chords. The errors only add up this way
//!   if every union keeps to its 3 nm.
//! - **Nothing proves that 3 nm.** The polygon library cuts a crossing
//!   off toward zero instead of rounding it, so each one can move by up
//!   to 1.415 nm, always the same way. Moving one onto a nearly flat
//!   edge makes that 2.123 nm, and a join adds at most 0.592 nm. Those
//!   fit. But the library also drops tiny pieces and repairs tiny
//!   self-crossings, and that has no known bound. So the pad is not a
//!   proof of the whole plan, and neither is what is left of it. An
//!   independent measurement still has to check it.
//! - A facet that only skims the ball can drop out of the scan. That
//!   leaves a depth of about 1e-12 mm.
//! - **The pad is an XY distance.** On nearly flat ground it is worth
//!   little depth: 0.00003 mm on a 3.7 degree face.
//! - Contact is read [`EVENT_LIFT`] above the stated tip, so a face that
//!   the tip only touches stays out. The overhead section moves up by
//!   1 to 3 times that amount. This can cut up to 3 nm deeper along Z.
//!   On nearly flat ground it can move the contour in XY by far more.
//! - The mesh's own error is separate, and is not in the pad.

use crate::geo2d::{Loop, Region};
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::machining3d::material_above;

use super::super::params::dirs;
use super::merge::{union_outlines, MAX_STAGES};
use super::outline::outlines_within;
use super::ShapedTool;

/// The radial growth (mm) of the region that is cut, over the cutter's
/// own size.
pub(crate) const CONTACT_PAD: f64 = 5e-4;

/// The tolerance (mm) for the number of scan directions. They leave a
/// circle of the corner radius a chord of at most a quarter of it.
const SCAN_TOL: f64 = 1e-4;

/// The chord limit (mm) of the corner scan. Up to 0.0002 would fit the
/// budget above. This leaves more room for its last row.
const SCAN_CHORD: f64 = 1e-4;

/// The chord error (mm) of the round joins.
const ARC_TOL: f64 = 2e-4;

/// The allowance (mm) for one union. It is not a proved bound: the
/// errors section says what it covers.
pub(super) const UNION_STEP: f64 = 3e-6;

/// The allowance (mm) for rounding one set of points to the lattice. A
/// point moves by at most 0.708 nm.
const POINT_STEP: f64 = 7.5e-7;

/// The rounding row of the budget: the corner's longest chain of unions
/// and its two sets of rounded points.
const ROUNDING: f64 = (MAX_STAGES + 4) as f64 * UNION_STEP + 2.0 * POINT_STEP;

// The three rows must fit in the pad.
const _: () = assert!(SCAN_CHORD + ARC_TOL + ROUNDING < CONTACT_PAD);

/// Contact is read this far (mm) above the tip. It matches the first
/// nudge of the overhead section, so both parts leave out a face at the
/// tip height.
const EVENT_LIFT: f64 = 1e-6;

/// One cutter's scan, shared by all levels.
pub(super) struct Scan {
    tool: ShapedTool,
    dirs: Vec<(f64, f64)>,
}

/// The two regions of one level, before they are grown.
pub(super) struct Parts {
    tool: ShapedTool,
    ball: Region,
    overhead: Region,
}

impl Scan {
    pub(super) fn new(tool: &ShapedTool) -> Self {
        let dirs = if tool.corner > 0.0 { dirs(tool.corner, SCAN_TOL) } else { Vec::new() };
        Self { tool: *tool, dirs }
    }

    /// How many directions the scan has.
    #[cfg(test)]
    pub(super) fn directions(&self) -> usize {
        self.dirs.len()
    }

    pub(super) fn parts(&self, facets: &[Triangle], tip: f64) -> Result<Parts, GenError> {
        let overhead = material_above(facets, tip + self.tool.corner)?;
        Ok(Parts { tool: self.tool, ball: self.ball(facets, tip)?, overhead })
    }

    /// The corner ball's region. It is empty for a flat tool.
    pub(super) fn ball(&self, facets: &[Triangle], tip: f64) -> Result<Region, GenError> {
        union_outlines(self.outlines(facets, tip)?)
    }

    /// Each facet's outline for the corner ball, in mesh order. A flat
    /// tool has none.
    pub(super) fn outlines(&self, facets: &[Triangle], tip: f64) -> Result<Vec<Loop>, GenError> {
        let c = self.tool.corner;
        if c <= 0.0 {
            return Ok(Vec::new());
        }
        let cz = tip + c + EVENT_LIFT;
        let near: Vec<Triangle> = facets
            .iter()
            .filter(|f| {
                let low = f.a.z.min(f.b.z).min(f.c.z);
                let high = f.a.z.max(f.b.z).max(f.c.z);
                low <= cz && high >= tip
            })
            .copied()
            .collect();
        outlines_within(&near, c, cz, &self.dirs, SCAN_CHORD)
    }
}

impl Parts {
    /// The region the axis must stay out of, with `pad` added to the
    /// cutter's radius.
    pub(super) fn grown(&self, pad: f64) -> Result<Region, GenError> {
        let corner = grow(&self.ball, self.tool.core() + pad)?;
        let flank = grow(&self.overhead, self.tool.radius() + pad)?;
        if corner.is_empty() {
            return Ok(flank);
        }
        if flank.is_empty() {
            return Ok(corner);
        }
        Ok(corner.union(&flank)?)
    }
}

/// `region` grown by `by`, with round joins.
pub(super) fn grow(region: &Region, by: f64) -> Result<Region, GenError> {
    if region.is_empty() {
        return Ok(Region::empty());
    }
    Ok(region.offset_fine(by, ARC_TOL)?)
}
