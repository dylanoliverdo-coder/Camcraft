//! The 2D Pocket's, the 2D Offset's and the Circular's Start point and
//! Exit point groups (#3325): typed in model X and Y or clicked in the
//! viewport; Apply commits the draft through the undoable command.
//!
//! Provenance: our own pick rows (`start_exit_rows`); no vendor material.

use camcraft_app::operation::OpParams;
use camcraft_app::units::Unit;
use egui::Ui;

use super::start_exit_rows::{exit, start, typed_group};

/// Both rows for a 2D Pocket or a 2D Offset draft, the Start row alone
/// for a 2D Adaptive draft (#3327); nothing for another kind.
pub(super) fn offset_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    if let OpParams::Adaptive2D { picks, .. } = params {
        let s = start(
            "the planner places the entry",
            "the helix or the dive of each level goes down at this point; a point outside the area the tool centre can reach, or one that the entry or the plan cannot hold, is refused by name",
            Some("click the part or the stock in the viewport, inside the region"),
        );
        typed_group(ui, u, &s, &mut picks.start);
        return;
    }
    // #3325: the 2D Pocket seats its first and last rings like the
    // 2D Offset's, and a zigzag's row at its nearer end; the row help
    // says its own refusals.
    if let OpParams::Pocket { picks, .. } = params {
        let help = Some("click the part or the stock in the viewport, on or beside the ring or the end of the row");
        let s = start(
            "each level's first ring or row starts where the planner seats it",
            "each level's first ring starts and descends nearest this point, a zigzag's first row at its nearer end; a point far from it is refused by name, and a pick is refused with Rest machining on, with Pre-drilled entry on or on a tilt",
            help,
        );
        let e = exit(
            "each level's last ring ends where its lap ends",
            "each level's last ring runs on to its point nearest this one; a point far from the last ring is refused by name",
            help,
        );
        typed_group(ui, u, &s, &mut picks.start);
        typed_group(ui, u, &e, &mut picks.exit);
        return;
    }
    let OpParams::Offset2D { picks, .. } = params else { return };
    let help = Some("click the part or the stock in the viewport, on or beside the ring");
    let s = start(
        "each level's first ring starts where the planner seats it",
        "each level's first ring starts and descends nearest this point; the first ring is the one that Pass starts at gives, and a point far from it is refused by name",
        help,
    );
    let e = exit("each level's last ring ends where its lap ends", "each level's last ring runs on to its point nearest this one; a point far from the last ring is refused by name", help);
    typed_group(ui, u, &s, &mut picks.start);
    typed_group(ui, u, &e, &mut picks.exit);
}

/// Both groups for a Circular draft (#3325); nothing for another kind. A
/// pick is a ray from the circle's centre: only its X and Y are read.
pub(super) fn circular_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    let OpParams::Circular { picks, .. } = params else { return };
    let help = Some("click inside the circle; the ray from the circle's centre through the click is read");
    let s = start(
        "the planner places the entry",
        "the first ring starts on the ray from the circle's centre through this point; a point at the centre or outside the circle is refused by name",
        help,
    );
    let e = exit(
        "the last ring ends where its lap ends",
        "the last ring cuts a full turn, then runs on to the ray through this point; a point at the centre or outside the circle is refused by name",
        help,
    );
    typed_group(ui, u, &s, &mut picks.start);
    typed_group(ui, u, &e, &mut picks.exit);
}

/// Both groups for the 3D kinds (#3329): typed only, the view has no pick for
/// them.
pub(super) fn surface_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    let (picks, first, last, says_first, says_last) = match params {
        OpParams::Finish3D { picks, .. } => (
            picks,
            "the first corner of the lines",
            "where the last line ends",
            "the lines start at their corner nearest this point; only the Parallel pattern takes it, another pattern is refused by name",
            "the last line ends at the corner nearest this point; only the Parallel pattern takes it, another pattern is refused by name",
        ),
        OpParams::Pocket3D { picks, .. } => (
            picks,
            "the planner places the entry of each level",
            "where the last pass ends",
            "the first pass of each level goes down nearest this point; a point that a level cannot hold is refused by name",
            "the last pass ends nearest this point; a point that it cannot reach is refused by name",
        ),
        OpParams::Deburr { picks, .. } => (
            picks,
            "the chains in the planner's order",
            "where the last chain ends",
            "the chain nearest this point is cut first; a point far from every chain is refused by name",
            "the chain nearest this point is cut last; a point far from every chain is refused by name",
        ),
        _ => return,
    };
    typed_group(ui, u, &start(first, says_first, None), &mut picks.start);
    typed_group(ui, u, &exit(last, says_last, None), &mut picks.exit);
}
