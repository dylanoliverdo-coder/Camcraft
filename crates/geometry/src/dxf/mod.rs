//! Bounded ASCII DXF import. Coordinates stay in drawing units; callers must resolve units.
//! Provenance: Autodesk's published DXF Reference; original implementation, no vendor code.
//!
//! Only planar, zero-width model-space geometry is accepted. Arcs remain analytic. SPLINE and
//! ELLIPSE are laid as tangent arcs within [`CURVE_TOLERANCE_MM`] (#1865). An INSERT of a
//! BLOCK is expanded into world geometry, with nesting and copy counts bounded (#1865).
//! This module performs no file I/O and has no dependency on the application or ECS.

mod biarc;
mod blocks;
mod curve_fit;
mod curves;
mod dictionaries;
mod document_writer;
mod entities;
mod hatch;
mod insert;
mod insert_curve;
mod insert_place;
mod nurbs;
mod pairs;
mod polyline;
mod reader;
mod types;
mod writer;

pub use curves::{CURVE_MAX_RADIUS_MM, CURVE_TOLERANCE_MM};
pub use document_writer::{write, write_bytes};
pub use insert::MAX_BLOCK_DEPTH;
pub use reader::{parse, parse_with_limits};
pub use types::{DxfError, ZERO_LENGTH_SEGMENT};
pub use writer::{ExportEntity, to_text};

/// The line or the arc from `start` to `end` with `bulge`; `None` when it cannot be represented.
pub(crate) fn bulge_segment(start: crate::geo2d::Point2, end: crate::geo2d::Point2, bulge: f64) -> Option<crate::drawing::Entity2D> {
    const KIND: &str = "HATCH";
    for value in [start.x, start.y, end.x, end.y] {
        entities::coordinate(value, KIND).ok()?;
    }
    entities::segment(start, end, bulge, KIND).ok()
}
