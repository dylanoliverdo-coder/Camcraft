//! The separation cut length that the native Classic Cut 2S job accepts (#6384): one limit, read by every
//! export and by the desktop check that tells the user before the post step.
//! Provenance: our own code; the 1 mm and zero rules are #2962 and #2984, specced from the control's
//! formal check described in the machine's public operating manual.

/// A closed contour needs this separation cut length (millimetres).
pub const CLOSED_MM: f64 = 1.0;
/// An open cutoff has no separation section.
pub const OPEN_MM: f64 = 0.0;

/// The separation cut length that a job needs: [`OPEN_MM`] for an open cutoff, else [`CLOSED_MM`].
#[must_use]
pub fn required_mm(open: bool) -> f64 {
    if open { OPEN_MM } else { CLOSED_MM }
}

/// Check the separation cut length of a job.
///
/// # Errors
/// The refusal text of the post when `separation_mm` is not the length that the job needs.
pub fn check(open: bool, separation_mm: f64) -> Result<(), String> {
    if separation_mm == required_mm(open) {
        return Ok(());
    }
    Err(if open {
        "Set the separation cut length (separationLengthMm) to zero for an open cutoff"
    } else {
        "Set the separation cut length (separationLengthMm) to 1.0 mm for this closed contour. A zero or unspecified separation cannot pass the control formal check"
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_contour_needs_one_millimetre_and_an_open_cut_zero() {
        assert!(check(false, 1.0).is_ok());
        assert!(check(true, 0.0).is_ok());
        let closed = check(false, 0.0).unwrap_err();
        assert!(closed.contains("1.0 mm for this closed contour"), "{closed}");
        assert!(check(false, 0.5).is_err());
        assert!(check(false, f64::NAN).is_err());
        let open = check(true, 1.0).unwrap_err();
        assert!(open.ends_with("to zero for an open cutoff"), "{open}");
        assert!(check(true, 0.5).is_err());
        assert_eq!(required_mm(true), 0.0);
        assert_eq!(required_mm(false), 1.0);
    }
}
