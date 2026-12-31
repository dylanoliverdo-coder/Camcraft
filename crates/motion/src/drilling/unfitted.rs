//! Named drops of hole recognition (#7012): a closed, inward-facing
//! round wall whose circle fit misses `FIT_TOL` is not a drilled hole
//! we can trust, so it is never stored, and never dropped in silence.
//! Provenance: our own rule from the Prime Directive (log diagnostics,
//! never hide them); the residual is the Kasa fit of `cylinder`.

use super::counterbore::Counterbore;
use super::hole::{CrossHole, Hole};
use super::recognize::{set, FIT_TOL};

use crate::geometry::Point3;

/// Widest wall residual, as a fraction of the fitted radius, that is
/// still read as a hole that missed its fit. Over it the wall is not
/// round at all (a slot's racetrack, a flat face) and drops unnamed,
/// as it did before #7012.
pub(super) const NEAR_ROUND: f64 = 0.1;

/// A wall that recognition found closed and facing its own axis, but
/// whose fit missed `FIT_TOL`. Its circle is a reading for the note
/// only: no centre is moved, guessed or stored from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unfitted {
    /// The fitted axis point at the wall's top (largest axis value).
    pub at: Point3,
    /// 0 = X, 1 = Y, 2 = Z: the candidate axis of the wall.
    pub axis: usize,
    /// The fitted radius of the wall.
    pub radius: f64,
    /// Farthest wall vertex from the fitted circle.
    pub residual: f64,
}

impl Unfitted {
    #[allow(clippy::too_many_arguments)] // the wall's frame and fit, read once in `classify`
    pub(super) fn of(along: usize, u: usize, v: usize, cu: f64, cv: f64, smax: f64, radius: f64, residual: f64) -> Self {
        let mut at = Point3::new(0.0, 0.0, 0.0);
        set(&mut at, u, cu);
        set(&mut at, v, cv);
        set(&mut at, along, smax);
        Self { at, axis: along, radius, residual }
    }

    /// The user-facing sentence: position, size and reason.
    #[must_use]
    pub fn note(&self) -> String {
        let axis = ["X", "Y", "Z"].get(self.axis).copied().unwrap_or("?");
        format!(
            "hole at X{:.3} Y{:.3} Z{:.3} (axis {axis}, about D{:.3}) not fitted: wall residual {:.3} mm is over {:.3} mm - not in the hole list",
            self.at.x,
            self.at.y,
            self.at.z,
            2.0 * self.radius,
            self.residual,
            FIT_TOL
        )
    }
}

/// `analyze`'s three readings: Z holes, radial holes, counterbores.
type Readings = (Vec<Hole>, Vec<CrossHole>, Vec<Counterbore>);

/// `analyze`, plus each wall it dropped because the fit missed.
#[must_use]
pub fn analyze_noted(tris: &[crate::geometry::Triangle]) -> (Readings, Vec<Unfitted>) {
    let mut misfits = Vec::new();
    let found = super::recognize::scan(tris, &mut misfits);
    (found, misfits)
}
