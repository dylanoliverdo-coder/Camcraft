//! The Tilted plane (3+2) group's "Pick a face" row (#6918): a Pick
//! button that arms the viewport face pick (`crate::tilt_face_pick`), and
//! the lines that report the face taken, the letters it set, the face's
//! height from the Plane origin and the last refusal. The group's editor
//! (`fields::orientation_editor`) runs inside the kind pages with the
//! draft params only, so the page hands the row its state through the
//! frame's temp data ([`hand_in`]) and acts on its click after the
//! fields ([`take_click`]) - the same seam as the height editors' tilt.
//!
//! Provenance: our own UI over plain 3+2 practice; no vendor material
//! consulted.

use egui::{Id, Ui};

use crate::state::State;
use crate::tilt_face_pick;

/// The row's state for this frame, handed in by the page.
const VIEW_ID: &str = "camcraft.tilt_pick.view";
/// Set by a click on the row's button.
const CLICK_ID: &str = "camcraft.tilt_pick.click";

/// The button's words, armed and idle.
pub(crate) const PICK: &str = "Pick a face";
pub(crate) const STOP: &str = "Stop picking";

#[derive(Clone, Default)]
struct View {
    armed: bool,
    lines: Vec<String>,
}

/// Before the page's fields: what the row shows this frame.
pub(super) fn hand_in(ui: &Ui, state: &State) {
    let view = View { armed: tilt_face_pick::collecting(state), lines: tilt_face_pick::report(state) };
    ui.data_mut(|d| {
        d.insert_temp(Id::unique(VIEW_ID), view);
        d.remove::<bool>(Id::unique(CLICK_ID));
    });
}

/// Inside the Tilted plane group: the button and the report. Nothing is
/// drawn where no page handed the row its state.
pub(super) fn row(ui: &mut Ui) {
    let Some(view) = ui.data(|d| d.get_temp::<View>(Id::unique(VIEW_ID))) else { return };
    let text = if view.armed { STOP } else { PICK };
    if super::pick_button::collect_button(ui, crate::pick_collectors::Collector::TiltFace, view.armed, text)
        .on_hover_text(
            "Click one flat face of a part in the viewport: Tool axis A and B are set so the tool stands square to it. \
             The Plane origin does not move. Apply keeps it (one undo step).",
        )
        .clicked()
    {
        ui.data_mut(|d| d.insert_temp(Id::unique(CLICK_ID), true));
    }
    for line in &view.lines {
        super::layout::note(ui, line.as_str());
    }
}

/// After the page's fields: a click on the button arms the pick, or
/// stops it while it collects.
pub(super) fn take_click(ui: &Ui, state: &mut State) {
    let clicked = ui.data_mut(|d| d.remove_temp::<bool>(Id::unique(CLICK_ID))).unwrap_or(false);
    if !clicked {
        return;
    }
    if tilt_face_pick::collecting(state) {
        tilt_face_pick::stop(state);
    } else {
        tilt_face_pick::arm(state);
    }
}
