//! Step 4 of the area-controls law, the include boundaries (#5640): each
//! include is a union with the area so far. An include on a clearing kind
//! that lies wholly inside the area already machined adds nothing; it was
//! accepted without effect, which reads as a limit that is not there. It
//! is refused by name, with the control that does limit the area. Split
//! from the pure law in `boundary` (the 400-line law).
//!
//! Provenance: our own design notes; the region booleans are the
//! clipper2 bridge (`geo2d`). No vendor material consulted.

use super::boundary::{AreaCtx, Family};
use super::*;

/// Below this (mm^2) an include adds nothing - the law's noise floor.
const AREA_EPS: f64 = 1e-4;

/// The stable core of the refusal of an include that adds no area.
pub const INCLUDE_ADDS_NOTHING: &str = "adds no area, so it limits nothing";

/// The include boundaries of `ctx`, united with `area` in order. On a
/// clearing kind an include that adds no area refuses by name.
pub(super) fn apply_includes(mut area: Region, ctx: &AreaCtx) -> Result<Region, GenError> {
    let mut earlier: Option<usize> = None;
    for (i, (mode, b)) in ctx.extra.iter().enumerate() {
        if *mode != BoundaryMode::Include {
            continue;
        }
        if ctx.family == Family::Clearing && b.difference(&area)?.area().abs() < AREA_EPS {
            let inside = match earlier {
                None => "the area the operation already machines".to_owned(),
                Some(k) => format!("the area already machined or added by include boundary {}", k + 1),
            };
            return Err(GenError::Invalid(format!(
                "include boundary {} lies wholly inside {inside} and {INCLUDE_ADDS_NOTHING} - an include adds area and never limits it; to keep the cut inside that loop, set it as the Boundary on the side that holds the loop (Side B, side 'outside', when the loop holds less of the operation's area than its outside), or exclude what must stay uncut",
                i + 1
            )));
        }
        area = area.union(b)?;
        earlier = Some(i);
    }
    Ok(area)
}
