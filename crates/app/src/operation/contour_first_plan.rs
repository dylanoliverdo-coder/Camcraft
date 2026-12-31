//! #9115: the first plan of a 2D Contour, where the arm reads the stock that
//! the program ahead left only after that plan. The plan reads the raw stock
//! top, so a tool that is not centre-cutting can be refused for stock that a
//! Face ahead already cut.
//!
//! Provenance: our own design notes on the level read (#6555); no vendor
//! material consulted.

use crate::machining2d::{ContourParams, GenError};
use camcraft_motion::approach::CENTER_CUT_REFUSAL;

/// The plan of `cp`, and `None`. Where that plan is refused because the tool
/// is not centre-cutting and `may_read` says that a cut is ahead: the plan of
/// the same job with a centre-cutting tool, and the refusal.
///
/// The second plan only shows the travel over which the stock is read. The
/// caller must plan again with the real tool and the stock that is left, or
/// return the refusal. It must never return the second plan.
pub(super) fn first_plan<T>(
    cp: &ContourParams,
    may_read: bool,
    mut plan: impl FnMut(&ContourParams) -> Result<T, GenError>,
) -> Result<(T, Option<GenError>), GenError> {
    let refusal = match plan(cp) {
        Ok(got) => return Ok((got, None)),
        Err(e) => e,
    };
    if !may_read || cp.links.approach.center_cutting || !refusal.to_string().contains(CENTER_CUT_REFUSAL) {
        return Err(refusal);
    }
    let mut twin = cp.clone();
    twin.links.approach.center_cutting = true;
    match plan(&twin) {
        Ok(got) => Ok((got, Some(refusal))),
        Err(_) => Err(refusal),
    }
}
