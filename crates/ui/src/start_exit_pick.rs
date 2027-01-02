//! Start point / Exit point viewport picks for 2D Contour and the slot
//! kinds (#1448, #1473 item 2, #3325). On the Lead in / Lead out tab, an
//! armed click on a part or stock face, edge or corner writes model `(x, y)` into the
//! page draft (`OpUi::params`'s `picks`). Apply / Generate then rides `EditOperationParams`,
//! undoable like any parameter edit; leaving the tab, closing the editor,
//! clearing a point, or applying disarms the pick. Fixtures and tilted
//! contours are refused by name and change nothing.
//!
//! Provenance: our own viewport pick over general CAM entry/exit point
//! selection on a 2D profile; no vendor material consulted.

use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams};
use camcraft_app::pick::FeaturePick;
use camcraft_app::units;

use crate::interact::project_uv;
use crate::state::{State, UiTarget};

/// Which path point a viewport pick sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartExitRole {
    Start,
    Exit,
}

impl StartExitRole {
    /// Human-readable noun used in banners, status lines and errors.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Start => "start point",
            Self::Exit => "exit point",
        }
    }
}

/// UI action emitted by the Lead tab rows for `op_page` to apply to `State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartExitAct {
    Toggle(StartExitRole),
    ClearIf(StartExitRole),
}

pub(crate) fn armed_id() -> egui::Id {
    egui::Id::unique("camcraft.start_exit_pick.armed")
}

pub(crate) fn act_id() -> egui::Id {
    egui::Id::unique("camcraft.start_exit_pick.act")
}

/// Arm viewport picking for `role` without inventing a coordinate.
pub fn arm(state: &mut State, role: StartExitRole) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::StartExit);
    state.op_ui.start_exit_pick = Some(role);
    *state.status = format!("Picking {}: click on the part or stock in the viewport", role.label());
}

/// Disarm viewport picking.
pub fn disarm(state: &mut State) {
    // #6366: a cancelled pick leaves no highlight; only an armed picker had one.
    if state.op_ui.start_exit_pick.take().is_some() {
        state.clear_pick_highlight();
    }
}

/// Toggle `role` on/off, or switch from the other role.
pub fn toggle(state: &mut State, role: StartExitRole) {
    if state.op_ui.start_exit_pick == Some(role) {
        disarm(state);
        *state.status = format!("Stopped picking {}", role.label());
    } else {
        arm(state, role);
    }
}

/// The tab whose Start point / Exit point groups take the viewport pick of
/// `params`, or `None` for a kind that has no viewport pick (#4674): the
/// Lead in / Lead out tab for the contour, the pocket, the slots and Bore;
/// Geometry for the Face (#3998), Drill and Thread (#3960).
#[must_use]
pub(crate) fn pick_tab(params: &OpParams) -> Option<usize> {
    use crate::egui_app::op_tabs::{SEC_GEO, SEC_LEADS, has_section};
    match params {
        OpParams::Contour { .. }
        | OpParams::Slot { .. }
        | OpParams::TrochoidalSlot { .. }
        | OpParams::Bore { .. }
        | OpParams::Offset2D { .. }
        | OpParams::Pocket { .. }
        | OpParams::Circular { .. }
        | OpParams::Adaptive2D { .. } => {
            Some(SEC_LEADS)
        }
        OpParams::Face { .. } | OpParams::Drill { .. } | OpParams::Thread { .. } => {
            Some(if has_section(params.kind(), SEC_LEADS) { SEC_LEADS } else { SEC_GEO })
        }
        _ => None,
    }
}

/// Whether viewport clicks currently route to Start/Exit point picking.
#[must_use]
pub fn collecting(state: &State) -> bool {
    state.op_ui.start_exit_pick.is_some()
        && !state.op_ui.name.is_empty()
        && state.panels_open.properties
        && state.properties_shown
        && pick_tab(&state.op_ui.params).is_some_and(|t| state.section_shown(t))
        && state.pane_target() == UiTarget::Operation(state.op_ui.name.clone())
}

/// Consume one viewport hit into the draft's start or exit point; fixtures,
/// non-finite picks, and tilted contours are refused by name and write nothing.
pub fn take(state: &mut State, found: &FeaturePick) {
    let Some(role) = state.op_ui.start_exit_pick else {
        return;
    };
    if model::find_by_name(&state.world, &found.entity)
        .is_some_and(|e| model::is_fixture(&state.world, &e))
    {
        *state.status = format!(
            "'{}' is a fixture - click on the part or stock for the {}",
            found.entity,
            role.label()
        );
        return;
    }
    let [x, y, z] = found.at;
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        *state.status = format!("that pick on '{}' has no finite position", found.entity);
        return;
    }
    // #3325: both slot kinds take the same viewport pick as the 2D Contour.
    let kind = state.op_ui.params.kind().info().label;
    let tilted = state.op_ui.params.tilt().is_some();
    let blocked = pocket_block(&state.op_ui.params);
    if pick_tab(&state.op_ui.params).is_none() {
        state.op_ui.start_exit_pick = None;
        return;
    }
    // #3960: a hole kind takes the centre of the hole that the click is on.
    let mut at = Point2::new(x, y);
    if let OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } = &state.op_ui.params {
        let Some(centre) = hole_under_click(holes, at) else {
            *state.status = format!("{kind}: that click is on no hole of this operation - click on one of its holes for the {}", role.label());
            return;
        };
        at = centre;
    }
    let (x, y) = (at.x, at.y);
    let Some(picks) = state.op_ui.params.path_picks_mut() else {
        state.op_ui.start_exit_pick = None;
        return;
    };
    if tilted {
        *state.status = format!("{kind}: clear tilt before picking the {}", role.label());
        return;
    }
    if let Some(what) = blocked {
        *state.status = format!("{kind}: clear {what} before picking the {}", role.label());
        return;
    }
    let pick = camcraft_app::path_picks::PathPick::xy(at);
    let list = match role {
        StartExitRole::Start => &mut picks.start,
        StartExitRole::Exit => &mut picks.exit,
    };
    if let Some(first) = list.first_mut() {
        *first = pick;
    } else {
        list.push(pick);
    }
    let u = state.units();
    *state.status = format!(
        "{kind} {}: ({} {}, {} {}) on '{}' - Apply or Generate to commit",
        role.label(),
        units::len(x, u, 3),
        u.as_str(),
        units::len(y, u, 3),
        u.as_str(),
        found.entity,
    );
}

/// #3325: the 2D Pocket setting beside which no pick is taken, as the
/// command door refuses it: a click writes nothing and no mark draws.
fn pocket_block(params: &OpParams) -> Option<&'static str> {
    match params {
        OpParams::Pocket { rest: Some(_), .. } => Some("Rest machining"),
        OpParams::Pocket { links, .. } if links.approach.predrilled => Some("Pre-drilled entry"),
        _ => None,
    }
}

/// How far outside a hole's circle a click still snaps to that hole, mm:
/// the click of an edge pick rides the rim, and a pick of the bore wall
/// lands a few pixels off.
const HOLE_SNAP: f64 = 0.5;

/// The centre of the hole that `at` is on (inside its circle plus
/// [`HOLE_SNAP`]); the nearest centre wins. `None` when `at` is on no hole.
fn hole_under_click(holes: &[camcraft_app::drilling::Hole], at: Point2) -> Option<Point2> {
    holes
        .iter()
        .map(|h| (h.xy, (at.x - h.xy.x).hypot(at.y - h.xy.y), h.radius))
        .filter(|(_, d, r)| d.is_finite() && r.is_finite() && *d <= r + HOLE_SNAP)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _, _)| c)
}

/// Screen-space viewport uv segment `([u0, v0], [u1, v1])`.
pub(crate) type Seg = ([f32; 2], [f32; 2]);

/// Screen-space viewport uv markers for the drafted `(start, exit)` points
/// projected at the operation's resolved `top_z` on the Lead in / Lead out tab.
#[must_use]
pub(crate) fn marks(state: &State, aspect: f64) -> (Vec<Seg>, Vec<Seg>) {
    let mut start_segs = Vec::new();
    let mut exit_segs = Vec::new();
    if !state.panels_open.properties
        || !state.properties_shown
        || state.op_ui.name.is_empty()
        || !pick_tab(&state.op_ui.params).is_some_and(|t| state.section_shown(t))
        || state.pane_target() != UiTarget::Operation(state.op_ui.name.clone())
    {
        return (start_segs, exit_segs);
    }
    if pocket_block(&state.op_ui.params).is_some() {
        return (start_segs, exit_segs);
    }
    let (picks, top_z) = match &state.op_ui.params {
        OpParams::Contour { picks, top_z, tilt: None, .. }
        | OpParams::Offset2D { picks, top_z, tilt: None, .. }
        | OpParams::Pocket { picks, top_z, tilt: None, .. }
        | OpParams::Circular { picks, top_z, tilt: None, .. }
        | OpParams::Adaptive2D { picks, top_z, tilt: None, .. }
        | OpParams::Slot { picks, top_z, tilt: None, .. }
        | OpParams::Bore { picks, top_z, .. }
        | OpParams::Drill { picks, top_z, .. }
        | OpParams::Thread { picks, top_z, .. } => (picks, top_z),
        OpParams::TrochoidalSlot { picks, top_z, .. } => (&picks.path, top_z),
        // #3998: the Face's rows are cut at `cut_z`.
        OpParams::Face { picks, cut_z, tilt: None, .. } => (&picks.path, cut_z),
        _ => return (start_segs, exit_segs),
    };
    let Some(op) = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
    else {
        return (start_segs, exit_segs);
    };
    // A display read (#3161): inside this scope a DXF sketch's Z span
    // reads the frame memo, so a still frame does not resample the sketch.
    let Some(z) = operation::display_heights(|| {
        operation::resolve_height(&state.world, op.setup.as_deref(), Some(&op.src), *top_z)
    }) else {
        return (start_segs, exit_segs);
    };
    let mvp = state.cam.mvp(aspect);
    if let Some(p) = picks.first(camcraft_app::path_picks::PickRole::Start).map(|k| k.xy).filter(|p| p.x.is_finite() && p.y.is_finite()) {
        crate::vertex_pick::vertex_marker(&mvp, [p.x, p.y, z], aspect, &mut start_segs);
    }
    if let Some(p) = picks.first(camcraft_app::path_picks::PickRole::Exit).map(|k| k.xy).filter(|p| p.x.is_finite() && p.y.is_finite()) {
        x_marker(&mvp, [p.x, p.y, z], aspect, &mut exit_segs);
    }
    (start_segs, exit_segs)
}

fn x_marker(
    mvp: &[[f32; 4]; 4],
    world: [f64; 3],
    aspect: f64,
    out: &mut Vec<([f32; 2], [f32; 2])>,
) {
    let Some(c) = project_uv(mvp, world) else {
        return;
    };
    let r = 0.008_f32;
    let rx = r / (aspect.max(1e-3) as f32);
    out.push(([c[0] - rx, c[1] - r], [c[0] + rx, c[1] + r]));
    out.push(([c[0] - rx, c[1] + r], [c[0] + rx, c[1] - r]));
}

#[cfg(test)]
#[path = "start_exit_pick_tests.rs"]
mod tests;
