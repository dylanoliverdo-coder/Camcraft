//! Shared 2D drawing data for import readers.
//! Provenance: CamCraft import types based on the public Autodesk DXF and W3C SVG references.

mod hatch;
mod resolve;
mod tolerances;
mod types;
mod units;

pub use hatch::{HatchVertex, MAX_HATCH_VERTICES, SkippedHatch};
pub use resolve::{ResolvedUnits, UnitError, UnitPolicy, resolve_units, scale_to_mm};
pub use tolerances::{DrawingTolerances, ToleranceError};
pub use types::{
    Drawing, Entity2D, ImportLimits, ImportSummary, Layer, LayeredEntity, TextAnnotation,
};
pub use units::{Unit, Units};
