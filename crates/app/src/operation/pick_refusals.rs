//! The by-name refusals that a pick is not taken with a stated setting
//! (#1448, #3324, #3325), one per pair of kind and setting, plus the hole
//! order of a pick (#3328). Each names the kind, the pick and the reason;
//! the command door (`pick_kinds::pick_refusal`) and the generator state
//! them in the same words. The design is `docs/decisions/1448-start-exit-shared.md`.
//!
//! Provenance: our own parameter model over the general machining practice
//! of a chosen entry and exit position; no vendor material.

use crate::path_picks::PickRole;

use super::types::{OpParams, WireContourOp};

/// The wire's exit pick beside what it is not cut with (#3332): the exit
/// is read on a vertical, single-pass, untabbed cut of one profile or
/// one open run. Each other cut starts or ends its passes at the
/// threading point, so the pair is refused by name at the command door
/// and at generation, never cut as something else. `None` when the op
/// states no exit point or none of those.
#[must_use]
pub(super) fn wire_exit_refusal(w: &WireContourOp) -> Option<String> {
    w.picks.first(PickRole::Exit)?;
    let with = if w.four_axis.is_some() {
        "a 4-axis cut - its two profiles are paired from the start hole, and the wire returns there".to_owned()
    } else if w.burnout.is_some() {
        "a no-core burnout - its rings are cut from the start hole, and the wire returns there".to_owned()
    } else if w.tabs.is_some() {
        "tabs - each stretch between tabs and the tab cut-off start from the threading point with the wire threaded".to_owned()
    } else if !w.skims.is_empty() {
        format!("{} skim pass(es) - every pass starts and ends at the threading point", w.skims.len())
    } else if w.taper_deg != 0.0 {
        format!("a {:.3} degree taper - a leaning cut returns to the threading point", w.taper_deg)
    } else {
        return None;
    };
    Some(format!("Wire Contour: an exit point is stated with {with}; clear the exit point or that setting"))
}

/// #3329: the 3D Pocket strategies that take no pick, by name. The
/// Adaptive (HSM) plan spirals out of its own entry bore, and the rest
/// pass ends where its last crumb ends, after the coarse ladder.
pub(super) fn pocket3d_pick_refusal(strategy: crate::machining2d::PocketStrategy, rest_rough: bool) -> Option<String> {
    if strategy == crate::machining2d::PocketStrategy::Adaptive {
        return Some(
            "3D Pocket: a start or exit point is not taken under the Adaptive strategy - its plan spirals out of its own entry bore; pick Zigzag, Waterline or Offset rings, or clear the point".into(),
        );
    }
    rest_rough.then(|| {
        "3D Pocket: a start or exit point is not taken with Rest roughing on - the rest pass cuts after the last level and ends where its last crumb ends; clear Rest roughing or the point".into()
    })
}

/// #3325: the 2D Pocket setting that takes no pick, by name. The rest
/// pass cuts after the last level and ends where its last crumb ends,
/// after the pocket's own rings, so a pick cannot seat on either. The
/// command door and the generator say it in the same words.
pub(super) fn pocket_pick_refusal(rest: bool) -> Option<String> {
    rest.then(|| {
        "2D Pocket: a start or exit point is not taken with Rest machining on - the rest pass cuts after the last level and ends where its last crumb ends; clear Rest machining or the point".to_owned()
    })
}

/// #3325 rework: the 2D Pocket on a tilt with a pick stated. The picks
/// seat the flat rings of a level; a tilted (3+2) plane is not one. The
/// command door names the role it refuses; the generator states the pair
/// in one line, beside the rest refusal, for a project file or a caller
/// that skipped the door.
pub(super) fn pocket_tilt_refusal(tilted: bool) -> Option<String> {
    tilted.then(|| {
        "2D Pocket: a start or exit point is not taken on a tilted (3+2) plane yet - clear the tilt or the point".to_owned()
    })
}

/// #3325 rework round 2: the 2D Pocket with Pre-drilled entry on and a
/// pick stated. The entry dives the proved hole, and the plan reseats on
/// the hole before the picks seat, so the stated point cannot hold on the
/// reseated plan. The command door and the generator say it in the same
/// words.
pub(super) fn pocket_predrilled_refusal(predrilled: bool) -> Option<String> {
    predrilled.then(|| {
        "2D Pocket: a start or exit point is not taken with Pre-drilled entry on - the entry dives the proved hole and the plan reseats on it; clear Pre-drilled entry or the point".to_owned()
    })
}

/// The cut order of this operation's hole list under its picks
/// (#3328), as indices into the list: `None` for a kind that has no
/// hole order, or with no pick (the list order). The refusal names
/// the kind: a pick that is on no hole, or both picks on one hole.
pub(super) fn hole_order(p: &OpParams) -> Result<Option<Vec<usize>>, String> {
    let (OpParams::Drill { holes, picks, .. } | OpParams::Bore { holes, picks, .. } | OpParams::Thread { holes, picks, .. }) = p else {
        return Ok(None);
    };
    if picks.is_empty() {
        return Ok(None);
    }
    let circles: Vec<_> = holes.iter().map(|h| (h.xy, h.radius)).collect();
    crate::drilling::hole_order(&circles, picks).map(Some).map_err(|why| format!("{}: {why}", p.kind().info().label))
}

/// `items` (one for each hole of the list, in the list order) in the
/// cut order that the picks give (#3328). No pick returns the list
/// order unchanged. This is the generator's second check of the
/// door's refusals, for a project file or a caller that skipped it.
pub(super) fn holes_in_pick_order<T: Clone>(p: &OpParams, items: &[T]) -> Result<Vec<T>, String> {
    Ok(match hole_order(p)? {
        Some(order) => crate::drilling::in_order(items, &order),
        None => items.to_vec(),
    })
}
