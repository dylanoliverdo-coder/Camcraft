//! The workspace frame (#5228, UI revD slice 3; engine #5229): the panes
//! draw as the kit's cards over the 3D view. The ground under them is the
//! view itself (#5354), over the viewport's own colour, so the cards read
//! as raised over the view. The view is no card: it has no tab bar and no
//! edge; its own body (the pointer law, the overlays) takes the room that
//! the docked cards leave free.
//! Provenance: our own code; no HSMWorks material involved.

use egui::{CornerRadius, Rect};
use solidcraft_panel_layout::Zone;
use solidcraft_ui_kit::panel_runtime::{HostFrame, egui_rect};

use super::engine::Engine;
use super::PaneBody;
use crate::egui_app::shell::Tab;
use crate::egui_app::theme::Tokens;

/// The gap between two cards, and between a card and the view's room. The
/// gap to the window edge, the ribbon and the status strip is the central
/// panel's own margin (8 pt at the sides, 0 above and 4 below since #5232).
pub(crate) const CARD_GAP: f32 = 6.0;

/// The ground of the workspace in `ui`: the whole central panel.
pub(super) fn ground_of(ui: &egui::Ui) -> Rect {
    ui.clip_rect()
}

/// The room the docked cards leave in `area`: right of the left cards,
/// left of the right cards, over the bottom row. Floating cards float over
/// it. A side whose cards are all folded (#5888) shows only their header
/// strips at the top of the column: the view takes the column under them
/// and starts below the strips, so a strip, the view cube and the heights
/// key never overlap. The whole area when that leaves nothing.
pub(super) fn view_room(area: Rect, frame: Option<&HostFrame>) -> Rect {
    let Some(frame) = frame else { return area };
    let open_on = |zone: Zone| frame.layout.sections.iter().any(|s| s.zone == zone && !s.collapsed);
    let mut room = area;
    for s in &frame.layout.sections {
        let outer = egui_rect(s.outer);
        if !outer.is_finite() {
            continue;
        }
        if s.collapsed && matches!(s.zone, Zone::Left | Zone::Right) && !open_on(s.zone) {
            room.min.y = room.min.y.max(outer.bottom() + CARD_GAP);
            continue;
        }
        match s.zone {
            Zone::Left => room.min.x = room.min.x.max(outer.right() + CARD_GAP),
            Zone::Right => room.max.x = room.max.x.min(outer.left() - CARD_GAP),
            Zone::Bottom => room.max.y = room.max.y.min(outer.top() - CARD_GAP),
            Zone::Floating | Zone::Window => {}
        }
    }
    if room.is_positive() { room } else { area }
}

/// Draw the whole workspace into `ui`: the ground, the view in its room,
/// then the cards over both. Returns the view's room, or the refusal of the
/// engine (the cards then do not draw this frame; the view still does).
pub(super) fn show<B: PaneBody + ?Sized>(ui: &mut egui::Ui, engine: &mut Engine, pal: &Tokens, body: &mut B) -> (Rect, Result<(), String>) {
    // The ground fills the whole central panel, its margin included: the
    // viewport colour, then the 3D view over it (#5354). Painted only, so
    // it takes no pointer.
    let ground = ground_of(ui);
    ui.painter().rect_filled(ground, CornerRadius::ZERO, pal.viewport);
    if let Some(tex) = body.ground() {
        egui::Image::from_texture(egui::load::SizedTexture::new(tex, ground.size())).paint_at(ui, ground);
    }
    let area = ui.max_rect();
    let prepared = engine.prepare(ui.ctx(), area, CARD_GAP);
    let room = view_room(area, engine.frame().filter(|_| prepared.is_ok()));
    // The view first, so each card sits over it (a floating one too).
    let mut view = ui.new_child(egui::UiBuilder::new().max_rect(room).id_salt("workspace.view"));
    view.set_clip_rect(room.intersect(ui.clip_rect()));
    body.draw(&mut view, &Tab::Viewport);
    let painted = prepared.and_then(|()| engine.paint(ui, body));
    (room, painted)
}

/// The shadow under the ribbon card (#5500): its blur width and how far it
/// drops. The panel cards' own shadow is the kit's (#5229).
const SHADOW_BLUR: u8 = 10;
const SHADOW_DROP: i8 = 2;
/// How much of the handle shade a card shadow keeps: the shade is made
/// for a sharp edge under a handle, a card's blur wants less of it.
const SHADOW_SHARE: f32 = 0.35;

/// The shadow under the ribbon card (#5500). The colour is the theme's
/// handle shade, the one shadow ink that each theme table already holds.
pub(crate) fn shadow(pal: &Tokens) -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, SHADOW_DROP],
        blur: SHADOW_BLUR,
        spread: 0,
        color: pal.handle_shade.gamma_multiply(SHADOW_SHARE),
    }
}
