//! What a DXF profile does when its stock moves: it lies on the top face of the
//! stock (#8412). Provenance: our own profile and setup frame laws.

use super::stores_places;
use crate::schema::{Location, Operation};
use crate::setup_align::{compose, inverse};

/// How the top face of a stock moves with a change: what a DXF profile on it
/// does. An error when the stock has no such face before or after.
pub(in crate::commands) type Ride = Result<Location, &'static str>;

/// The [`Ride`] from the face before to the face after.
pub(in crate::commands) fn ride(before: Result<Location, &'static str>, after: Result<Location, &'static str>) -> Ride {
    Ok(compose(after?, inverse(before?)))
}

pub(super) const NO_FACE: &str = "clear its places before this move: the stock has no flat top face for its DXF profile";

pub(super) fn ridden(op: &Operation, ride: Option<Ride>) -> Result<Option<Location>, &'static str> {
    match ride {
        Some(Err(_)) if stores_places(&op.params) => Err(NO_FACE),
        Some(Err(_)) | None => Ok(None),
        Some(Ok(delta)) => Ok(Some(delta)),
    }
}
