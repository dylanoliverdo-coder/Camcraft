//! The swarf kinds' tolerance door (#4855): the tolerance is the
//! envelope law's finish budget, and the edge's allowance on a rapid out
//! of a cut can reach it, so it has a stated upper bound. The bound is
//! a create-and-edit door and a generation refusal, never a load one: a
//! project saved with a larger tolerance still opens and saves as it
//! was, and its operation says by name why it does not generate.
//!
//! Provenance: our own domain model.

use crate::operation::types::params::OpParams;

/// The largest Swarf and Advanced Swarf tolerance, mm. A finish budget
/// past a millimetre is a roughing allowance, not a finish tolerance;
/// the decision record is `docs/decisions/4855-rapid-flute-allow-bound.md`.
pub const SWARF_TOLERANCE_MAX: f64 = 1.0;

impl OpParams {
    /// The by-name refusal the command doors (create, edit, paste,
    /// retype) hold an operation to: [`Self::stored_refusal`], then the
    /// swarf tolerance bound.
    #[must_use]
    pub fn named_refusal(&self) -> Option<String> {
        self.stored_refusal().or_else(|| self.swarf_tolerance_refusal())
    }

    /// The refusal of a swarf tolerance above [`SWARF_TOLERANCE_MAX`], by
    /// field and value; `None` at or below it and for every other kind
    /// (positivity is `is_sane`'s). Generation asks it too (`collect_job`),
    /// for an operation a project file brought past the doors.
    #[must_use]
    pub fn swarf_tolerance_refusal(&self) -> Option<String> {
        let (OpParams::Swarf { tolerance, .. } | OpParams::AdvancedSwarf { tolerance, .. }) = self else {
            return None;
        };
        (*tolerance > SWARF_TOLERANCE_MAX)
            .then(|| format!("tolerance must be at most {SWARF_TOLERANCE_MAX} mm for a swarf operation (got {tolerance})"))
    }
}
