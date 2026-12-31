//! The tolerances of a 2D drawing import (#5143), in millimetres, with one named set for each
//! import path. Each preset keeps the value of the constant that the path uses today.
//! Provenance: our own import bounds (#1865, #743, #4711); no outside source.

use super::{Drawing, ResolvedUnits, UnitError};

/// Tolerances in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawingTolerances {
    /// The largest distance between a SPLINE, ELLIPSE or SVG curve and the arcs or lines it was
    /// read as.
    pub curve_mm: f64,
    /// The largest gap between two entity ends that a chain joins.
    pub join_mm: f64,
    /// The largest distance of a point from an axis that still counts as on the axis.
    pub axis_mm: f64,
    /// The largest distance between two boundaries that still counts as a touch.
    pub touch_mm: f64,
}

/// A tolerance that is not a finite positive number.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
#[error("the drawing tolerance {name} = {value} mm is not a finite positive number")]
pub struct ToleranceError {
    pub name: &'static str,
    pub value: f64,
}

impl DrawingTolerances {
    /// DXF sketches: `dxf::CURVE_TOLERANCE_MM`, `sketch_chains::DEFAULT_JOIN_TOLERANCE`,
    /// `boundary_chains` `TOUCH`.
    pub const SKETCH: Self = Self {
        curve_mm: 1e-3,
        join_mm: 0.01,
        axis_mm: 1e-3,
        touch_mm: 1e-3,
    };
    /// SVG sketches: `svg::CHORD_TOLERANCE_MM`, otherwise as [`Self::SKETCH`].
    pub const SVG_SKETCH: Self = Self {
        curve_mm: 5e-3,
        ..Self::SKETCH
    };
    /// Fixture profiles: `dxf_profile` `JOIN_TOL` and `AXIS_TOL`.
    pub const FIXTURE_PROFILE: Self = Self {
        curve_mm: 1e-3,
        join_mm: 1e-3,
        axis_mm: 1e-3,
        touch_mm: 1e-3,
    };
    /// Tool holder profiles: `tool_profile_dxf` `JOIN_TOL` and `AXIS_SNAP_TOL` (camcraft-tools).
    pub const TOOL_PROFILE: Self = Self {
        curve_mm: 1e-3,
        join_mm: 1e-4,
        axis_mm: 1e-5,
        touch_mm: 1e-3,
    };

    /// Refuse each tolerance that is not a finite positive number, by its name.
    pub fn validate(&self) -> Result<(), ToleranceError> {
        let fields = [
            ("curve_mm", self.curve_mm),
            ("join_mm", self.join_mm),
            ("axis_mm", self.axis_mm),
            ("touch_mm", self.touch_mm),
        ];
        match fields
            .into_iter()
            .find(|(_, v)| !(v.is_finite() && *v > 0.0))
        {
            Some((name, value)) => Err(ToleranceError { name, value }),
            None => Ok(()),
        }
    }

    /// Refuse a drawing whose curves, read in millimetres, were laid as arcs within more than
    /// `curve_mm` (#1865). A drawing with no such curve passes.
    pub fn check_curves(&self, drawing: &Drawing, units: ResolvedUnits) -> Result<(), UnitError> {
        let Some(used) = drawing.curve_tolerance else {
            return Ok(());
        };
        let used_mm = used * units.mm_per_unit();
        if used_mm.is_nan() || used_mm > self.curve_mm * (1.0 + 1e-9) {
            return Err(UnitError::CurveTolerance {
                used_mm,
                bound_mm: self.curve_mm,
            });
        }
        Ok(())
    }
}
