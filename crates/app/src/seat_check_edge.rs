//! The thin-floor edge reading of the vise jaws (#9489 review 2, S1): what to
//! say when the jaws touch only an edge of a cut stock, as the thin floor that
//! a contour leaves round the part. Moved out of `seat_check_vise` so that both
//! files stay within the 400-line law; the vise seat judge calls it for its lip
//! case, and the soft jaws call it for their plain jaws.
//! Provenance: our own geometry over the faces and heights of `held_stock`.

use super::Scene;
use crate::held_stock::{Plan, Range};

/// The undercut of a dovetail is not in the drawn jaw, so its flanks are not judged.
pub(super) const DOVETAIL: &str = "The jaws have a dovetail lip: the flanks of a dovetail are not judged";

/// Material that is lower than this in the jaws is an edge and no side, mm.
const EDGE: f64 = 1.0;
/// How far the side can stand behind such an edge before it is said, mm.
const BEHIND: f64 = 0.5;

/// What to say when the jaws touch only an edge of a cut stock, as the thin floor
/// that a contour leaves round the part: the part itself stands off them.
pub(super) fn on_an_edge(s: &Scene, plan: &Plan, z: Range, wide: Range, on: Range) -> Option<String> {
    if !s.held.cut() || !s.held.exact() {
        return None;
    }
    // A jaw that is itself low, as over a grip step, asks for half of what it has. The
    // steel there goes on above the jaw: a side does, and a floor ends in the jaw.
    let side = s.held.faces_over(plan, z, wide, (EDGE.min(0.5 * (z.1 - z.0)), EDGE));
    let side = match side {
        Ok(side) => side,
        Err(why) => return Some(format!("its grip cannot be judged: {why}")),
    };
    // With nothing higher there, each column is of the edge.
    let (behind, off) = match side {
        Some(side) => (side, (side.0 - on.0).max(on.1 - side.1)),
        None => ((0.0, 0.0), f64::INFINITY),
    };
    if off <= BEHIND {
        return None;
    }
    let steel = s.held.height_outside(plan, z, wide, behind);
    let what = format!("the jaws hold {steel:.3} mm of steel, as a thin floor round the part is");
    Some(if off.is_finite() { format!("{what}; the part stands {off:.3} mm off them. Cut the floor away, or clamp on the part") } else { what })
}
