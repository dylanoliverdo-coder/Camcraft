//! The 2D Offset's Start point and Exit point groups (#3325): typed in
//! model X and Y or clicked in the viewport; Apply commits the draft
//! through the undoable command.
//!
//! Provenance: our own pick rows (`start_exit_rows`); no vendor material.

use camcraft_app::operation::OpParams;
use camcraft_app::units::Unit;
use egui::Ui;

use super::start_exit_rows::{EXIT_GROUP, START_GROUP, typed_group};
use crate::start_exit_pick::StartExitRole;

/// Both groups for a 2D Offset draft; nothing for another kind.
pub(super) fn offset_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    let OpParams::Offset2D { picks, .. } = params else { return };
    let start = ["Start point stated", "Start X", "Start Y", "Clear start"];
    let exit = ["Exit point stated", "Exit X", "Exit Y", "Clear exit"];
    let help = "click the part or the stock in the viewport, on or beside the ring";
    typed_group(
        ui,
        u,
        START_GROUP,
        start,
        "each level's first ring starts and descends nearest this point; the first ring is the one that Pass starts at gives, and a point far from it is refused by name",
        Some((StartExitRole::Start, help)),
        &mut picks.start,
    );
    typed_group(
        ui,
        u,
        EXIT_GROUP,
        exit,
        "each level's last ring runs on to its point nearest this one; a point far from the last ring is refused by name",
        Some((StartExitRole::Exit, help)),
        &mut picks.exit,
    );
}
