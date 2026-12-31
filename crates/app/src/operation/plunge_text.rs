//! Issue #7469: the words a post refusal gives for a non-centre-cutting
//! plunge - the tool, the place of the move, and the word on the
//! operation's own entry. Our own design notes; no vendor material
//! consulted.

use crate::cl::Toolpath;
use crate::verify::Warning;

use super::{OpParams, Operation};

/// #9729: what the text of a holder in stock says on a rapid that turns the tool axis by
/// 180 degrees or more. The check reads the two ways round, also where the limits of the
/// machine permit one only, so the text names the turn and the way out.
pub const TWO_WAY_TURN: &str = "the tool axis turns by 180 degrees or more on this rapid, and the check reads both ways round: \
     raise the Clearance height until the holder is clear on both";

/// Whether `w` names the shank or the holder in stock on such a turn of `path`.
#[must_use]
pub fn on_a_two_way_turn(w: &Warning, path: &Toolpath) -> bool {
    matches!(*w, Warning::ShankHit { at, part: false, .. } if crate::verify::turns_two_ways(path, at))
}

/// #7469: the name a non-centre-cutting plunge's refusal gives - the
/// tool and the place of the move, read off the path the verdict was
/// judged on, and the word on the operation's own entry when that entry
/// is a Helix or a Ramp. For the shank or the holder on a feed at a copy
/// of a pattern folder, the note that names the copy (#9342). For the same on
/// a rapid that turns by 180 degrees or more, [`TWO_WAY_TURN`]. The empty
/// string for every other warning; an
/// index past the path's end names the tool only, for no move to read a
/// place of (the ShankHit text's bare fallback, in prose).
pub fn plunge_named(w: &Warning, op: &Operation, path: &Toolpath) -> String {
    let at = match *w {
        Warning::CenterCutPlunge { at } => at,
        // #9342: the note has the copy where the stock stands.
        Warning::ShankHit { at, .. } if path.moves.get(at).is_some_and(|m| m.kind != crate::cl::MoveKind::Rapid) => {
            return super::feed_copies::copy_said(&path.notes).map_or_else(String::new, |n| format!(" - {n}"));
        }
        _ if on_a_two_way_turn(w, path) => return format!(" - {TWO_WAY_TURN}"),
        _ => return String::new(),
    };
    let named = match path.moves.get(at) {
        Some(m) => format!(" - tool {}, plunge at X{:.3} Y{:.3} Z{:.3}", op.tool, m.to.x, m.to.y, m.to.z),
        None => format!(" - tool {}", op.tool),
    };
    // #9347: the place above is the one of the first copy; the note has the copy where the stock stands.
    if let Some(copy) = super::plunge_copies::copy_said(&path.notes) {
        let place = if copy.starts_with(super::rapid_copies::SHOWN) { "" } else { " at the first place" };
        return format!("{named}{place}; {copy}");
    }
    // #7469 review: the law convicts only a straight axial feed descent.
    // A Helix orbits and a Ramp leans, so a convicted move is never the
    // entry move of an operation that selects one (a Ramp's first level
    // falls back to a plunge - and that plunge is exactly a descent the
    // entry did not remove). The refusal says so, and names what helps:
    // a tool that cuts at its centre, or a hole drilled ahead (#7469).
    match op_entry(&op.params) {
        Some(crate::machining3d::Entry3D::Helix) => {
            format!("{named} - the Helix entry does not remove this plunge: a centre-cutting tool permits it")
        }
        Some(crate::machining3d::Entry3D::Ramp) => {
            format!("{named} - the Ramp entry does not remove this plunge: a centre-cutting tool permits it")
        }
        _ => named,
    }
}

/// The operation's entry, where its params state one (#7469 review: the
/// refusal reads the entry the operation selected).
fn op_entry(params: &OpParams) -> Option<crate::machining3d::Entry3D> {
    match params {
        OpParams::Contour { entry, .. }
        | OpParams::Pocket { entry, .. }
        | OpParams::Adaptive2D { entry, .. }
        | OpParams::Offset2D { entry, .. }
        | OpParams::Circular { entry, .. }
        | OpParams::Slot { entry, .. }
        | OpParams::Pocket3D { entry, .. }
        | OpParams::RotaryOffset { entry, .. }
        | OpParams::MultiAxisRough { entry, .. } => Some(*entry),
        _ => None,
    }
}
