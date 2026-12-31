//! The 3D Finish tool law by pattern (#1531): a ball cuts every pattern;
//! a flat end mill or bull-nose cuts the Waterline pattern only, at a
//! stated stepdown. Asked by the commands that make, re-tool, retype or
//! edit the operation, by the tool problem the tree and the post read,
//! and again by generation - a mismatch is refused by name, never cut.
//!
//! #8072: the text of the note on ground that takes the ball and not the
//! ball with its stock to leave is here too ([`narrow_note`]).
//!
//! Provenance: Z-level finishing with flat and bull-nose cutters is
//! general machining practice, read against our own generators (only
//! the Waterline pattern plans with the cutter's own shape). No vendor
//! material consulted.

use flecs_ecs::prelude::World;

use crate::finishing3d::FinishPattern;
use crate::model;
use crate::tools::{Tool, ToolKind};

use super::OpParams;

/// Whether `kind` is a flat end mill or bull-nose: the tools 3D Finish
/// takes in its Waterline pattern only.
#[must_use]
pub fn is_shaped(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::EndMill | ToolKind::BullNose)
}

/// Why `tool` cannot cut a 3D Finish with this pattern. `None` when it
/// can. A missing stepdown is generation's to name: a new Waterline
/// states it after it is made.
#[must_use]
pub fn refusal(tool: &str, def: &Tool, pattern: FinishPattern) -> Option<String> {
    (is_shaped(def.kind) && pattern != FinishPattern::Waterline).then(|| {
        format!(
            "'{tool}' is a {}: the {pattern:?} pattern of 3D Finish cuts with a ball-nose - pick the Waterline pattern and state its stepdown, or use a ball-nose",
            def.kind
        )
    })
}

/// Why `tool` cannot run the 3D Finish `params`: the pattern law, then the
/// stock to leave (#8072). Only a ball grown by the allowance is a ball
/// again, so only a ball-nose leaves it; every other cutter refuses a
/// value that is not 0 by name. `None` for every other kind.
#[must_use]
pub fn params_refusal(tool: &str, def: &Tool, params: &OpParams) -> Option<String> {
    let OpParams::Finish3D { pattern, stock_to_leave, .. } = params else {
        return None;
    };
    refusal(tool, def, *pattern).or_else(|| {
        (!is_ball(def.kind) && *stock_to_leave != 0.0).then(|| {
            format!("'{tool}' is a {}: 3D Finish leaves stock with a ball-nose only - set the stock to leave to 0, or use a ball-nose", def.kind)
        })
    })
}

/// Whether `kind` is a ball-nose: the one tool every 3D Finish pattern
/// cuts with. [`ball_refusal`] and the page's cache key share it.
#[must_use]
pub fn is_ball(kind: ToolKind) -> bool {
    kind == ToolKind::BallNose
}

/// Why generation refuses a 3D Finish whose tool is not a ball-nose
/// (#6371: the page's spacing note asks it too). `None` for a ball.
#[must_use]
pub fn ball_refusal(tool: &str, kind: ToolKind) -> Option<String> {
    (!is_ball(kind)).then(|| format!("3D Finish needs a ball-nose tool, '{tool}' is a {kind}"))
}

/// The command door: [`params_refusal`] for the tool the operation names.
/// Open for every other kind and for a name that is not a tool (the
/// tool door names that one).
#[must_use]
pub fn door(world: &World, params: &OpParams, tool: &str) -> Option<String> {
    if !matches!(params, OpParams::Finish3D { .. }) {
        return None;
    }
    let def = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e))?;
    params_refusal(tool, &def, params)
}

/// A NEW 3D Finish made with a flat end mill or bull-nose takes the
/// Waterline pattern, the one that cuts with it. Called where the op is
/// made from the seed with a known tool (the ribbon's quick-add, MCP
/// `add_operation` before its params patch); a pattern the caller
/// states afterwards still wins, and meets [`door`].
pub fn seed_finish3d_for_tool(params: &mut OpParams, kind: ToolKind) {
    if let OpParams::Finish3D { pattern, waterlines, .. } = params
        && is_shaped(kind)
    {
        *pattern = FinishPattern::Waterline;
        *waterlines = true;
    }
}

/// #8072: the note of a 3D Finish that leaves `leave` mm, for the place
/// `spot` that takes the tool's ball and not the ball with that stock around
/// it (the shank and the holder are not read). Lengths are in the document's
/// unit, which is named; a zero is printed with no sign. The place is in
/// model coordinates: those of the path before the work offset is taken off
/// at the post. `turned` says that the operation was planned in a turned
/// frame (a tilted plane, or a work offset rotated about Z); the place is
/// then in that frame, and the note says so.
///
/// The amount is how far this pass stays off the model there. It is what
/// stays only where no earlier operation took more.
#[must_use]
pub fn narrow_note(spot: &crate::finishing3d::TightSpot, leave: f64, unit: crate::units::Unit, turned: bool) -> String {
    let len = |mm: f64, decimals: usize| {
        let text = crate::units::len(mm, unit, decimals);
        let zero = text.bytes().all(|b| matches!(b, b'-' | b'0' | b'.'));
        if zero { text.replace('-', "") } else { text }
    };
    let u = unit.suffix();
    let frame = if turned { "the turned frame of this operation" } else { "model coordinates" };
    let alike = if spot.alike { "; one of the places that keep as much" } else { "" };
    format!(
        "3D Finish: narrow ground keeps more than the {} {u} stock to leave - the tool's ball fits at X{} Y{} Z{} ({u}, {frame}{alike}), but not with that stock around it: this pass stays {} {u} off the model there",
        len(leave, 3),
        len(spot.at.x, 2),
        len(spot.at.y, 2),
        len(spot.at.z, 2),
        len(spot.kept, 3)
    )
}

#[cfg(test)]
mod ball_refusal_tests {
    use super::*;

    #[test]
    fn only_a_ball_nose_passes_and_the_others_are_named() {
        assert_eq!(ball_refusal("BN", ToolKind::BallNose), None);
        assert!(is_ball(ToolKind::BallNose) && !is_ball(ToolKind::EndMill) && !is_ball(ToolKind::BullNose));
        for kind in [ToolKind::EndMill, ToolKind::BullNose] {
            let why = ball_refusal("T1", kind).expect("a non-ball tool is refused");
            assert!(why.contains("needs a ball-nose tool, 'T1'"), "{why}");
        }
    }

    /// #8072: no cutter but a ball-nose leaves stock; each is refused by
    /// name, and at 0 the pattern law alone answers.
    #[test]
    fn only_a_ball_nose_takes_a_stock_to_leave() {
        let base = crate::tools::catalog().into_iter().next().map(|(_, t)| t).expect("catalog");
        let with = |s: f64| {
            let mut p = super::super::seed_params(super::super::OpType::Finish3D.ordinal());
            let OpParams::Finish3D { pattern, stock_to_leave, .. } = &mut p else { panic!("3D Finish seed") };
            (*pattern, *stock_to_leave) = (FinishPattern::Waterline, s);
            p
        };
        for kind in [ToolKind::EndMill, ToolKind::BullNose, ToolKind::BallNose, ToolKind::Taper, ToolKind::Drill] {
            let def = Tool { kind, ..base.clone() };
            assert_eq!(params_refusal("T1", &def, &with(0.0)), None, "{kind}: 0 changes nothing");
            let why = params_refusal("T1", &def, &with(0.3));
            assert_eq!(why.is_none(), kind == ToolKind::BallNose, "{kind}: {why:?}");
            assert!(why.is_none_or(|w| w.contains("'T1'") && w.contains("stock to leave")), "{kind}");
        }
    }
}
