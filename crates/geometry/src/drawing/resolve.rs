//! One unit rule for 2D drawings (#5143): the policy of each import path, the scale to
//! millimetres, and a refusal by name for each case that has no safe unit.
//! Provenance: our own refusal laws (#4711, #743, #6559) over the Autodesk DXF $INSUNITS codes.

use super::{Drawing, Entity2D, LayeredEntity, Unit, Units};
use crate::geo2d::Point2;

/// Which unit wins when the file and the call can each state one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitPolicy {
    /// The file's unit wins. The call's unit is used only for a file that states none. A call
    /// unit that contradicts the file is refused (fixture and tool profiles: #4711, #743, #6559).
    FileWins,
    /// The call's unit wins over each file unit, an unsupported code included (DXF sketches).
    CallerWins,
    /// The file and the call never both state a unit, also when they agree (SVG with a size).
    RefuseBoth,
}

/// The unit that a drawing is read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedUnits {
    /// The unit that the file states.
    pub file: Units,
    /// The unit that the coordinates are read in.
    pub applied: Unit,
}

impl ResolvedUnits {
    /// Millimetres for each drawing unit.
    pub fn mm_per_unit(self) -> f64 {
        self.applied.millimeters_per_unit()
    }

    /// The call's unit was used, not a unit of the file.
    pub fn caller_unit_used(self) -> bool {
        self.file != Units::Known(self.applied)
    }
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum UnitError {
    /// The file states no unit and the call states none. The extents are in drawing units.
    #[error(
        "the drawing states no units and the call states none; a unit is never guessed. \
         The drawing is {width} x {height} drawing units"
    )]
    Missing { width: f64, height: f64 },
    #[error("the drawing states unit code {code}, which is not a supported unit")]
    Unsupported { code: i32 },
    /// [`UnitPolicy::FileWins`]: the text is that of [`Units::conflict_with`].
    #[error("{}", Units::Known(*file).conflict_with(Some(*call)).unwrap_or_default())]
    Conflict { file: Unit, call: Unit },
    /// [`UnitPolicy::RefuseBoth`]: the file states its unit, thus the call must not.
    #[error("the drawing states its unit ({file:?}); leave the unit out of the call ({call:?})")]
    StatedTwice { file: Unit, call: Unit },
    #[error("the drawing unit scale {scale} is not a finite positive number")]
    InvalidScale { scale: f64 },
    /// The curves were laid as arcs within more than the bound, once read in millimetres.
    #[error(
        "the curves of the drawing were read within {used_mm} mm, more than the {bound_mm} mm bound"
    )]
    CurveTolerance { used_mm: f64, bound_mm: f64 },
    #[error("a coordinate of the drawing is not finite in millimetres")]
    Overflow,
}

/// The unit that `drawing` is read in, with `stated` the unit that the call gives (if any).
/// Each policy refuses a drawing with no unit from the file or the call, an unsupported file
/// unit that the policy does not let the call replace, and a scale that is not finite positive.
pub fn resolve_units(
    drawing: &Drawing,
    stated: Option<Unit>,
    policy: UnitPolicy,
) -> Result<ResolvedUnits, UnitError> {
    let file = drawing.units;
    let applied = match (policy, file, stated) {
        (UnitPolicy::FileWins, Units::Known(f), Some(call)) if f != call => {
            return Err(UnitError::Conflict { file: f, call });
        }
        (UnitPolicy::RefuseBoth, Units::Known(f), Some(call)) => {
            return Err(UnitError::StatedTwice { file: f, call });
        }
        (UnitPolicy::CallerWins, _, Some(call)) => call,
        (_, Units::Known(unit), _) | (_, Units::MissingOrUnitless, Some(unit)) => unit,
        (_, Units::MissingOrUnitless, None) => {
            let (lo, hi) = crate::sketch_data::bounds(&drawing.primitives).unwrap_or_default();
            return Err(UnitError::Missing {
                width: hi.x - lo.x,
                height: hi.y - lo.y,
            });
        }
        (_, Units::Unsupported(code), _) => return Err(UnitError::Unsupported { code }),
    };
    let scale = applied.millimeters_per_unit();
    if !(scale.is_finite() && scale > 0.0) {
        return Err(UnitError::InvalidScale { scale });
    }
    Ok(ResolvedUnits { file, applied })
}

/// The entities of `drawing` in millimetres. Angles do not change. A coordinate or a radius
/// that is not finite after the scale is refused ([`UnitError::Overflow`]).
pub fn scale_to_mm(
    drawing: &Drawing,
    units: ResolvedUnits,
) -> Result<Vec<LayeredEntity>, UnitError> {
    let k = units.mm_per_unit();
    let at = |p: Point2| {
        let q = Point2::new(p.x * k, p.y * k);
        if q.x.is_finite() && q.y.is_finite() {
            Ok(q)
        } else {
            Err(UnitError::Overflow)
        }
    };
    let length = |r: f64| {
        if (r * k).is_finite() {
            Ok(r * k)
        } else {
            Err(UnitError::Overflow)
        }
    };
    let scaled = |item: &LayeredEntity| -> Result<LayeredEntity, UnitError> {
        let primitive = match item.primitive {
            Entity2D::Line { start, end } => Entity2D::Line {
                start: at(start)?,
                end: at(end)?,
            },
            Entity2D::Arc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => Entity2D::Arc {
                center: at(center)?,
                radius: length(radius)?,
                start_angle,
                sweep_angle,
            },
            Entity2D::Circle { center, radius } => Entity2D::Circle {
                center: at(center)?,
                radius: length(radius)?,
            },
        };
        Ok(LayeredEntity {
            layer: item.layer.clone(),
            primitive,
        })
    };
    drawing.primitives.iter().map(scaled).collect()
}
