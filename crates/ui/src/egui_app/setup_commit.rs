//! The Stock and Work zero fields apply when they are committed (flow slice
//! 6): there is no Apply button. A page marks its draft as edited; this
//! module turns the edited draft into one undoable command when the edit is
//! done - at once for a typed value, a choice or a click, and at the release
//! of the pointer for a drag, so a drag is one undo step.
//!
//! A draft that the command refuses is not kept: the reason shows on the page
//! and the fields go back to the document.
//!
//! Provenance: our own page law over our own commands; no vendor material.

use egui::{Rect, Ui};

use camcraft_app::commands::SetStock;
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_fit::{self, FitKind};
use camcraft_app::{model, setup};

use crate::state::{CommandKind, ErrorScope, State, StockEdit};

/// A stock as its command takes it: the shape, the place and the turn.
type Pose = (StockShape, [f64; 3], [f64; 4]);

/// Queue what the page left edited. `page` is the area of the fields: a
/// pointer that was pressed there is still in the edit. Runs on each frame,
/// so an edit is not lost when another page opens.
pub(super) fn settle(ui: &Ui, state: &mut State, page: Rect) {
    if state.stock_ui.edit.is_none() && !state.wcs_ui.edited {
        return;
    }
    let held = ui.input(|i| i.pointer.any_down() && i.pointer.press_origin().is_some_and(|p| page.contains(p)));
    if held {
        return;
    }
    // The commit belongs to the setup and the document that the draft was
    // made in. What the frame queued before it (a switch of the setup or of
    // the document) runs after it, never before.
    let queued = state.pending.len();
    if let Some(edit) = state.stock_ui.edit.take() {
        stock(state, edit);
    }
    if std::mem::take(&mut state.wcs_ui.edited) && super::wcs_footer::pending(state) {
        super::wcs_page::apply_wcs_drafts(state);
    }
    let mine = state.pending.len().saturating_sub(queued);
    state.pending.rotate_right(mine);
}

fn stock(state: &mut State, edit: StockEdit) {
    match drafted(state, edit) {
        Ok(pose) if edit != StockEdit::Confirm && is_placed(state, &pose) => {}
        Ok((shape, pos, rot)) => state.pending.push_back(CommandKind::SetStockPose { shape, pos, rot }),
        Err(why) => {
            state.refuse(ErrorScope::Setup, why);
            state.drop_setup_drafts();
            // A first stock that was refused leaves nothing behind to mirror:
            // the numbers of the draft go too, or the next valid field would
            // still carry the refused one.
            if setup::stock_entity(&state.world, setup::active(&state.world).as_deref()).is_none() {
                state.stock_ui.reset_stock();
            }
        }
    }
}

/// The stock that the draft asks for, through the construction of the command
/// that will set it, so the page and the command refuse the same drafts.
pub(super) fn drafted(state: &State, edit: StockEdit) -> Result<Pose, String> {
    let s = &state.stock_ui;
    let rot = s.draft_rot().ok_or("stock not set: a turn angle is not a number")?;
    let (shape, pos) = if edit == StockEdit::Fit && s.shape != 2 {
        let active = setup::active(&state.world);
        // Only a lathe's page shows the length to clamp, so only a lathe's bar has it.
        let lathe = camcraft_app::part_in_spindle::work_kind(&state.world, active.as_deref()) == camcraft_app::machine::Kind::Lathe;
        let clamp = if lathe { s.fit_clamp } else { 0.0 };
        let kind = if s.shape == 1 { FitKind::Bar { margin: s.fit_margin, clamp } } else { FitKind::Sides(s.fit_sides) };
        let (shape, at) = stock_fit::fitted_turned(&state.world, active.as_deref(), kind, rot)?;
        (shape, [at.x, at.y, at.z])
    } else {
        (s.draft_shape(), [s.x, s.y, s.z])
    };
    let location = Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot };
    SetStock::new(&state.world, shape.clone(), location).map_err(|err| format!("stock not set: {err}"))?;
    Ok((shape, pos, rot))
}

/// The document's stock is this one already: a field that was committed
/// without a change makes no undo step.
fn is_placed(state: &State, (shape, pos, rot): &Pose) -> bool {
    let active = setup::active(&state.world);
    let Some(e) = setup::stock_entity(&state.world, active.as_deref()) else { return false };
    let Some(at) = model::transform_of(&state.world, &e) else { return false };
    let dot: f64 = at.rot.iter().zip(rot).map(|(a, b)| a * b).sum();
    model::stock_def_of(&state.world, &e).as_ref() == Some(shape)
        && [at.pos.x, at.pos.y, at.pos.z] == *pos
        && 1.0 - dot.abs() <= 1e-12
}
