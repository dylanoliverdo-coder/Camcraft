//! The viewport's bottom control bar (#1198 slice a): a rounded grey
//! ribbon floating over the bottom edge of the 3D pane, carrying the view
//! buttons that used to stack under the view cube - frame, iso,
//! shaded/wireframe, toolpaths and world axes - and since slice b the Move
//! mode that puts drag handles on the selected part (`crate::move_drag`),
//! since slice c (#2047) the Rotate mode that puts turn rings on it
//! (`crate::turn_drag`). Since revD slice 5 (#5231) the ribbon is the
//! Display pill: a kit card with revD's corner radius, a toolbar node in the accessibility tree, and
//! the hint line in its own row under it (`viewport_hint`).
//!
//! Provenance: the floating button ribbon of interactive 3D CAD viewports,
//! written from published CAD practice - no vendor material.
//!
//! Layout is pure arithmetic on the pane rect, like `viewport_hud::Hud`, so the
//! pointer layer and the paint pass agree on every pixel. The buttons' act
//! and their glyphs live here; the compass stays in `viewport_hud`. Each button
//! keeps its old effect: `Frame` is a queued command, the toggles are direct
//! view-state writes (the camera's immediate-mode exemption).

use crate::actions;
use crate::state::{DisplayMode, DragMode, State};
use crate::viewport::ProjectionMode;

/// Button side, the gap between buttons, the ribbon's inner padding and its
/// margin from the pane's bottom edge.
pub(crate) const NAV_PX: f32 = 26.0;
const NAV_GAP: f32 = 4.0;
const PAD: f32 = 6.0;
/// The row under the pill that holds the hint line (#5231, revD slice 5):
/// the pill rests on top of it.
pub(crate) const HINT_ROW: f32 = 18.0;
const BOTTOM_MARGIN: f32 = 6.0 + HINT_ROW;
/// The Display button is wider than the others: its icon, the word
/// "Display" and a caret (#5231, as revD).
pub(crate) const DISPLAY_W: f32 = 74.0;
/// The word on the Display button.
pub(crate) const DISPLAY_WORD: &str = "Display";
/// The pill's two widths (#5497). Full: the Display button and revD's four
/// view buttons (`PILL_NAVS`). Compact: the Display button alone; the four
/// buttons are rows of its menu then. The pill never goes away.
#[cfg(test)]
pub(crate) const FULL_W: f32 = full_w_for(super::viewport_toolbar::DEFAULT.len());
pub(crate) const COMPACT_W: f32 = DISPLAY_W + 2.0 * PAD;
/// The pane width from which the pill is full: its own width and a side room.
const ROOM_BESIDE: f32 = 48.0;
/// The Move / Rotate controls row is wider than the pill; the pill's
/// extended panel grows to it (the pane's width is the limit).
const CTRL_W: f32 = 340.0;
const BAR_H: f32 = NAV_PX + 2.0 * PAD;
const CTRL_H: f32 = 52.0;
const ROW_GAP: f32 = 4.0;
const BAR_RADIUS: f32 = 8.0;
/// The accessible name of the Display pill (#5231): the ribbon itself, a
/// toolbar that holds the Display menu button and the view buttons.
pub(crate) const PILL_LABEL: &str = "Display pill";

/// The ribbon's corner radius: revD's card radius at rest and when the
/// Move / Rotate controls row extends it (the revD mockups show a card
/// with small corners, not round ends).
#[must_use]
pub(crate) fn pill_radius() -> f32 {
    BAR_RADIUS
}

/// Camera buttons (#1198 follow-up): the projection is a direct
/// view-state write like the display-mode toggle; the orbit / pan /
/// zoom tools latch the drag onto that mode and leave the shortcut to
/// the vertex (a tool latched is a tool any drag obeys). View state
/// like the camera - never commands, never saved.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Nav {
    /// Reframe the whole document - the F key's button twin.
    Frame,
    /// The house isometric, yaw 0.9 / pitch 0.5.
    Iso,
    /// Wireframe on and off: one press gives the hidden-line wireframe from
    /// each mode, the next gives shaded with edges (the Display menu has
    /// the four modes).
    Wire,
    /// Open or close the Display menu (#2818, `display_menu`): display
    /// mode, Look at and graphics.
    Display,
    /// Draw every cached path, not just the selected op's.
    Paths,
    /// The dimmed world origin axes. No pill button since #5497: the Display
    /// menu has its row ("Origin axes"); the kind keeps its act and label.
    #[cfg_attr(not(test), allow(dead_code))]
    Axes,
    /// Viewport picks may reach the far side of the part (#692). Off by
    /// default; when on, a click sends `through: true`.
    PickThrough,
    /// Move mode (#1198 b): the selected part wears axis handles whose
    /// balls drag it. Off by default.
    Move,
    /// Rotate mode (#2047): the selected part wears turn rings that turn
    /// it about an axis through its centre. Off by default.
    Rotate,
    /// Perspective <-> Orthographic, the Display menu's Projection flyout's twin. No pill
    /// button since #5497: the Display menu has the two radios.
    #[cfg_attr(not(test), allow(dead_code))]
    Projection,
    /// Latch the drag onto the orbit tool whatever the button.
    Orbit,
    /// Latch the drag onto the pan tool whatever the button.
    Pan,
    /// Latch the drag onto the zoom tool whatever the button.
    Zoom,
    /// #5892: the six standard views, looking at the model from that side
    /// (`viewport_toolbar::view_dir`): front, back, left, right, top, bottom.
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    /// #5892: job commands a person may put on the bar: each one is the
    /// ribbon's command (Generate, Simulate, Post).
    Generate,
    Simulate,
    Post,
}

/// The pill, left to right (#5497, revD): Display, fit all, toolpaths, iso
/// view and the shaded / wireframe switch.
#[cfg(test)]
pub(crate) const PILL_NAVS: [Nav; 5] = [Nav::Display, Nav::Frame, Nav::Paths, Nav::Iso, Nav::Wire];
/// The other toggles live in the Display menu (`display_menu`): rows of
/// its "Tools" group. World axes and projection are menu rows already.
pub(crate) const MENU_TOOLS: [Nav; 6] =
    [Nav::Move, Nav::Rotate, Nav::PickThrough, Nav::Orbit, Nav::Pan, Nav::Zoom];

/// Every button kind, with its act and glyph. `NAV_COUNT` is its length.
#[cfg(test)]
pub(crate) const NAV_COUNT: usize = 22;
#[cfg(test)]
pub(crate) const NAVS: [Nav; NAV_COUNT] = [
    Nav::Frame,
    Nav::Iso,
    Nav::Wire,
    Nav::Display,
    Nav::Paths,
    Nav::Axes,
    Nav::PickThrough,
    Nav::Move,
    Nav::Rotate,
    Nav::Projection,
    Nav::Orbit,
    Nav::Pan,
    Nav::Zoom,
    Nav::Front,
    Nav::Back,
    Nav::Left,
    Nav::Right,
    Nav::Top,
    Nav::Bottom,
    Nav::Generate,
    Nav::Simulate,
    Nav::Post,
];

/// The buttons' effects, once each. `FrameAll` is a queued command like the
/// F key's; the toggles are direct view-state writes exactly as panes.rs
/// flips them (never commands - the camera's exemption).
pub(crate) fn act(state: &mut State, kind: Nav) {
    match kind {
        Nav::Frame => actions::frame_all(state),
        Nav::Iso => actions::view_iso(state),
        Nav::Wire => {
            state.display = match state.display {
                m if m.is_wireframe() => DisplayMode::ShadedEdges,
                _ => DisplayMode::Wireframe,
            };
            state.persist_view();
        }
        Nav::Display => state.display_menu_open = !state.display_menu_open,
        Nav::Paths => state.toggle_all_toolpaths(),
        Nav::Axes => state.show_world_axes = !state.show_world_axes,
        Nav::PickThrough => {
            state.pick_through = !state.pick_through;
            *state.status = pick_through_label(state.pick_through).to_string();
        }
        Nav::Move => {
            state.move_handles = !state.move_handles;
            // Leaving Move mode drops a drag in flight - nothing queued.
            // One gizmo shows both kinds of handle (#2624).
            crate::move_drag::cancel(state);
            crate::turn_drag::cancel(state);
            state.rotate_handles = state.move_handles;
            *state.status = move_label(state.move_handles).to_string();
        }
        Nav::Rotate => {
            if state.move_handles {
                // The legacy shortcut chooses a value, never hides a ring.
                state.handle_bar.turn_value = true;
                return;
            }
            state.rotate_handles = !state.rotate_handles;
            crate::move_drag::cancel(state);
            crate::turn_drag::cancel(state);
            state.move_handles &= !state.rotate_handles;
            *state.status = rotate_label(state.rotate_handles).to_string();
        }
        Nav::Projection => {
            state.cam.projection = match state.cam.projection {
                ProjectionMode::Perspective => ProjectionMode::Orthographic,
                ProjectionMode::Orthographic => ProjectionMode::Perspective,
            };
            *state.status = projection_label(state.cam.projection).to_string();
        }
        Nav::Front | Nav::Back | Nav::Left | Nav::Right | Nav::Top | Nav::Bottom => {
            if let Some(d) = super::viewport_toolbar::view_dir(kind) {
                actions::orient_view(state, d);
            }
        }
        // The ribbon's own command (`viewport_toolbar::press` is the door).
        Nav::Generate | Nav::Simulate | Nav::Post => super::viewport_toolbar::press(state, kind),
        Nav::Orbit | Nav::Pan | Nav::Zoom => {
            let wanted = match kind {
                Nav::Orbit => DragMode::Orbit,
                Nav::Pan => DragMode::Pan,
                _ => DragMode::Zoom,
            };
            state.nav_tool = if state.nav_tool == Some(wanted) {
                None
            } else {
                Some(wanted)
            };
            *state.status = state
                .nav_tool
                .map_or_else(|| NAV_TOOL_CLEAR.to_string(), |t| nav_tool_label(t).to_string());
        }
    }
}

/// True when the button's switch is on: the pill paints it lit, and the
/// Display menu's row of the same kind shows it checked.
#[must_use]
pub(crate) fn is_active(state: &State, kind: Nav) -> bool {
    match kind {
        Nav::Frame | Nav::Iso | Nav::Generate | Nav::Post => false,
        Nav::Front | Nav::Back | Nav::Left | Nav::Right | Nav::Top | Nav::Bottom => false,
        Nav::Simulate => state.sim.is_some(),
        Nav::Wire => state.display.is_wireframe(),
        Nav::Display => state.display_menu_open,
        Nav::Paths => state.show_all_paths,
        Nav::Axes => state.show_world_axes,
        Nav::PickThrough => state.pick_through,
        Nav::Move => state.move_handles,
        Nav::Rotate => state.rotate_handles,
        Nav::Projection => state.cam.projection == ProjectionMode::Orthographic,
        Nav::Orbit => state.nav_tool == Some(DragMode::Orbit),
        Nav::Pan => state.nav_tool == Some(DragMode::Pan),
        Nav::Zoom => state.nav_tool == Some(DragMode::Zoom),
    }
}

/// Paint the ribbon and its buttons, with hover help for each icon.
pub(crate) fn draw(
    ui: &egui::Ui,
    bar: egui::Rect,
    nav: &[(Nav, egui::Rect)],
    state: &State,
    hover: Option<egui::Pos2>,
) {
    let ink = super::ground_ink::cube();
    let stroke = egui::Stroke::new(1.0, ink.rim);
    // The ribbon is a kit navigation card: panel ground, border rim. Its
    // corner is revD's card radius (#5231).
    let radius = pill_radius();
    ui.painter().rect_filled(bar, radius, ink.bar);
    ui.painter().rect_stroke(bar, radius, stroke, egui::StrokeKind::Inside);
    // The pill is a toolbar for assistive tools; hover only, so the
    // viewport under it keeps its pointer (as each button below).
    let pill = ui.interact(bar, ui.scope_id().with("viewport_display_pill"), egui::Sense::hover());
    pill.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Toolbar, true, PILL_LABEL));
    for &(kind, r) in nav {
        let active = is_active(state, kind);
        let hov = hover.is_some_and(|p| r.contains(p));
        let lab = label(kind);
        let tip = tooltip(kind, state);
        let resp = ui.interact(r, ui.scope_id().with(("viewport_nav", kind)), egui::Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lab));
        if hov && state.drag.is_none() {
            resp.on_hover_text(tip);
        }
        let fill = if hov { ink.button_hover } else { ink.button };
        ui.painter().rect_filled(r, 5.0, fill);
        if ink.outline_buttons {
            // The light ground outlines the button like a kit control.
            ui.painter().rect_stroke(r, 5.0, stroke, egui::StrokeKind::Inside);
        }
        let tone = if active { ink.glyph_on } else { ink.glyph_off };
        // A command that the ribbon would grey out stands dim here too.
        let tone = if super::viewport_toolbar::live(state, kind) { tone } else { tone.gamma_multiply(0.45) };
        let s = egui::Stroke::new(1.4, tone);
        let icon = egui::Rect::from_min_size(r.min, egui::vec2(NAV_PX, NAV_PX));
        glyphs::draw(ui, kind, icon, s, ink.triad, state.cam.projection);
        if kind == Nav::Display {
            display_word(ui, r, s.color);
        }
    }
}

/// The word "Display" and a caret after the icon of the Display button.
fn display_word(ui: &egui::Ui, r: egui::Rect, ink: egui::Color32) {
    let font = egui::FontId::proportional(12.0);
    let g = ui.ctx().fonts_mut(|f| f.layout_no_wrap(DISPLAY_WORD.to_owned(), font, ink));
    let at = egui::pos2(r.min.x + NAV_PX, r.center().y - g.size().y * 0.5);
    ui.painter().galley(at, g, ink);
    let c = egui::pos2(r.max.x - 9.0, r.center().y);
    let stroke = egui::Stroke::new(1.2, ink);
    ui.painter().line_segment([c + egui::vec2(-3.0, -1.5), c + egui::vec2(0.0, 1.5)], stroke);
    ui.painter().line_segment([c + egui::vec2(0.0, 1.5), c + egui::vec2(3.0, -1.5)], stroke);
}

#[cfg(test)]
#[path = "viewport_bar_tests.rs"]
mod tests;

#[path = "viewport_bar_glyphs.rs"]
mod glyphs;

#[path = "viewport_bar_layout.rs"]
mod layout;

pub(crate) use layout::*;

#[path = "viewport_bar_controls.rs"]
pub(crate) mod controls;

pub(crate) use controls::HandleBarState;

#[path = "viewport_bar_text.rs"]
pub(crate) mod text;

pub(crate) use text::*;
