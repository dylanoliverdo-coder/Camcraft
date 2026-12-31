//! Issue #870: the header line of the WCS page that says where the origin is in words, and whether the fields differ from the placed WCS. A user cut air and then looked for the button that applies the origin: since flow slice 6 there is none, a committed field moves the origin (`setup_commit`). Our own page law; no vendor material consulted.

use egui::{RichText, Ui};

use camcraft_app::geometry::quat_from_euler;
use camcraft_app::geometry::IDENTITY_Q;
use camcraft_app::{model, setup, units};

use crate::state::State;

/// The header line: "G54 origin: top of stock, front-left corner - the
/// program's zero point" (#2501: plain words, no coordinate notation).
pub(super) fn origin_line(ui: &mut Ui, state: &State) {
    ui.label(RichText::new(origin_text(state)).strong());
}

pub(super) fn origin_text(state: &State) -> String {
    let active = setup::active(&state.world);
    let label = setup::wcs_label(&state.world, active.as_deref());
    if setup::wcs_entity(&state.world, active.as_deref()).is_none() {
        return format!("{} - the program's zero point", crate::gizmo_label::offset_words(&state.world, active.as_deref()));
    }
    let u = state.units();
    let placed = crate::lathe_zero::placed_words(state, active.as_deref());
    let words = placed.map_or_else(|| crate::stock_corner_cache::origin_words(state, active.as_deref(), u, &|v| units::len(v, u, 2)), str::to_owned);
    format!("{label} origin: {words} - the program's zero point")
}

/// Whether the page's fields hold edits the placed WCS does not carry
/// yet. An unplaced WCS sits at the world origin, square.
pub(super) fn pending(state: &State) -> bool {
    let active = setup::active(&state.world);
    let placed = setup::wcs_entity(&state.world, active.as_deref()).and_then(|e| model::transform_of(&state.world, &e));
    let (pos, rot) = placed.map_or(([0.0; 3], IDENTITY_Q), |l| ([l.pos.x, l.pos.y, l.pos.z], l.rot));
    let d = &state.wcs_ui;
    // A non-finite draft counts as pending: it is not what is placed.
    let moved = [d.x, d.y, d.z].iter().zip(pos).any(|(a, b)| (a - b).abs().partial_cmp(&1e-9).is_none_or(|o| o.is_gt()));
    // Compared as rotations, not as angle triples: two triples can name
    // one rotation (yaw 180 and -180).
    let q = quat_from_euler(d.roll_deg.to_radians(), d.pitch_deg.to_radians(), d.yaw_deg.to_radians());
    let dot: f64 = q.iter().zip(rot).map(|(a, b)| a * b).sum();
    // 1e-14 is a turn of about 0.00002 degrees: a typed 0.005 degrees counts.
    let turned = dot.abs().partial_cmp(&(1.0 - 1e-14)).is_none_or(|o| o.is_lt());
    moved || turned
}
