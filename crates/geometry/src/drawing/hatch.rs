//! What an import keeps of a HATCH that it does not cut (#10168): its layer and its boundary.
//! Provenance: our own design; a boundary path is a closed polyline with the DXF bulge (the
//! tangent of a quarter of the turn) for each arc, as the public DXF Reference defines it.
use crate::geo2d::Point2;

/// The most boundary vertices and hatches together that one drawing keeps.
pub const MAX_HATCH_VERTICES: usize = 200_000;

/// A HATCH entity that import skipped. It is no contour, and no operation cuts it. Its
/// boundary can be an outline that the drawing has in no other form.
#[derive(Clone, Debug, PartialEq)]
pub struct SkippedHatch {
    pub layer: String,
    /// The closed boundary paths; `None` when the boundary could not be read.
    pub paths: Option<Vec<Vec<HatchVertex>>>,
}

/// A vertex of a closed boundary path. The last vertex goes to the first one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HatchVertex {
    pub at: Point2,
    /// The bulge of the piece that starts here: 0 is a line, above 0 turns counterclockwise.
    pub bulge: f64,
}

impl SkippedHatch {
    /// The vertices of all paths, and one for the hatch itself.
    #[must_use]
    pub fn cost(&self) -> usize {
        self.paths.iter().flatten().fold(1_usize, |sum, path| sum.saturating_add(path.len()))
    }
}
