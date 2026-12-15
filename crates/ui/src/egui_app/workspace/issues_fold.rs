//! The Issues card's fold (#5503, revD slice 10): the bottom card folds to
//! the Issues pill at the lower left of the view, with the counts as text
//! and a glyph ("1 failed · 1 stale · 1 note"). Since #5953 the pill is the
//! kit's viewport status row (`StatusKind::Attention`); the counts are its
//! setting text, and a click on them puts the card back. The kit's own collapse
//! button and the card's close both fold it: the card leaves the engine
//! (which remembers its place) and the pill stands. So the counts never
//! leave the screen, and a refusal never hides behind a closed card. A
//! click on the pill puts the card back, open, where it was.
//! The fold is view state: immediate-mode, never a command, never in the
//! project file.
//! Provenance: our own code; no HSMWorks material involved.

use egui::{Rect, Vec2, pos2, vec2};
use solidcraft_panel_layout::Mutation;
use solidcraft_ui_kit::{StatusAction, StatusItem, StatusKind, StatusPresentation};

use super::engine::{self, Engine};
use super::issues_tip;
use super::places;
use crate::egui_app::issues_card;
use crate::egui_app::shell::Tab;
use crate::egui_app::theme::Tokens;
use crate::egui_app::viewport_hud;
use crate::state::State;

/// The space between the pill and the edge of the view, and between the
/// pill and the view's control bar.
const INSET: f32 = 8.0;
const GAP: f32 = 6.0;
/// The pill's largest share of the view width: the job text is dropped
/// before the pill takes more (the counts always stay).
const SHARE: f32 = 0.6;
/// What the kit's pill takes round its setting text (disc, name, close).
const CHROME: f32 = 150.0;
/// The pill's size before its first frame has measured it.
const FIRST_SIZE: Vec2 = vec2(240.0, 36.0);

fn size_key() -> egui::Id {
    egui::Id::NULL.with("issues-pill-size")
}

/// The pill's size as the last frame drew it.
fn last_size(ctx: &egui::Context) -> Vec2 {
    ctx.data(|d| d.get_temp(size_key())).unwrap_or(FIRST_SIZE)
}

/// The pill's top edge: at the view's lower left, or just over the view's
/// control bar (and its Move / Rotate strip) when a narrow view would put
/// the pill beside the bar.
fn pill_top(view: Rect, size: Vec2) -> f32 {
    let low = view.bottom() - INSET - size.y;
    let Some(hud) = viewport_hud::Hud::with_controls(view, true) else { return low };
    if view.left() + INSET + size.x + GAP > hud.bar.left() { hud.bar.top() - GAP - size.y } else { low }
}

/// Whether the Issues card shows as its pill: closed, or its card folded.
pub(super) fn is_pilled(engine: &Engine) -> bool {
    let layout = engine.layout();
    !places::is_open(layout, &Tab::Issues) || places::section_of(layout, &Tab::Issues).is_some_and(|s| s.collapsed)
}

/// Once a frame before the cards lay out: a folded Issues card that is
/// alone in its card leaves the engine, so the view takes its room and the
/// pill stands in its place. Returns whether the layout moved.
pub(super) fn settle(engine: &mut Engine) -> Result<bool, String> {
    let Some(instance) = engine::instance_of(&Tab::Issues) else { return Ok(false) };
    let folded_alone = places::section_of(engine.layout(), &Tab::Issues)
        .is_some_and(|s| s.collapsed && s.tabs.len() == 1);
    if !folded_alone {
        return Ok(false);
    }
    engine.apply(vec![Mutation::Close { instance }])?;
    Ok(true)
}

/// The setting text of the pill: the counts, then the running job when the
/// pill has room for it.
fn setting(ui: &egui::Ui, state: &State, counts: issues_card::rows::Counts, room: f32) -> String {
    let mut text = if counts.total() == 0 { "No issues".to_owned() } else { counts.text() };
    if let Some(job) = issues_card::jobs::pill_text(state) {
        let both = format!("{text} \u{b7} {job}");
        let font = egui::FontId::monospace(solidcraft_theme::Tokens::get().font_small);
        if ui.painter().layout_no_wrap(both.clone(), font, egui::Color32::PLACEHOLDER).size().x <= room {
            text = both;
        }
    }
    text
}

/// Draw the Issues pill at the lower left of the view body while the card
/// is folded, and unfold the card on a click. Returns whether a pill was
/// drawn (false when the card is open or the view has no room).
pub(super) fn pill(ui: &mut egui::Ui, engine: &mut Engine, state: &mut State, status: &mut StatusPresentation, _pal: &Tokens) -> Result<bool, String> {
    if !is_pilled(engine) {
        return Ok(false);
    }
    // The kit draws in its weight families: with none bound (the engine
    // refused the fonts, and says so) the pill does not draw.
    if !ui.ctx().fonts(|f| engine::weights_bound(f.definitions())) {
        return Ok(false);
    }
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    let view = Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    if !view.is_positive() {
        return Ok(false);
    }
    crate::egui_app::icons::ensure_kit_icons();
    // One collect per frame: the counts and the tooltip read the same rows.
    let rows = issues_card::rows::collect(state);
    let counts = issues_card::rows::Counts::from_rows(&rows);
    let total = counts.total();
    let item = StatusItem {
        id: "issues".to_owned(),
        kind: if total == 0 { StatusKind::Result } else { StatusKind::Attention },
        name: Tab::Issues.title().to_owned(),
        setting: setting(ui, state, counts, (view.width() * SHARE - CHROME).max(0.0)),
        has_key: false,
        editable: true,
        clear_key: None,
    };
    let ctx = ui.ctx().clone();
    let size = last_size(&ctx);
    // The kit's row hangs from the top centre of the room it is given:
    // that room puts the pill at the lower left, where it was.
    let top = pill_top(view, size);
    let centre = view.left() + INSET + size.x / 2.0;
    let half = size.x.max(view.width() / 2.0);
    let free = Rect::from_min_max(pos2(centre - half, top - solidcraft_theme::Tokens::get().space_8), pos2(centre + half, view.bottom()));
    let mut unfold = false;
    for action in solidcraft_ui_kit::viewport_status_row(&ctx, free, std::slice::from_ref(&item), status, |_, _| {}) {
        match action {
            StatusAction::Edit(_) => unfold = true,
            // An issue goes when its cause is fixed: the pill cannot clear.
            StatusAction::Clear(_) | StatusAction::ClearAll => {
                *state.status = "Issues go when their cause is fixed: the pill cannot be cleared".to_owned();
            }
        }
    }
    if let Some(drawn) = solidcraft_ui_registry::rect_of("viewport_status:row")
        && (drawn.size() - size).abs().max_elem() > 0.5
    {
        ctx.data_mut(|d| d.insert_temp(size_key(), drawn.size()));
        ctx.request_repaint();
    }
    if let Some(drawn) = solidcraft_ui_registry::rect_of("viewport_status:row") {
        issues_tip::show(&ctx, drawn, &issues_tip::text(&rows));
    }
    if unfold {
        places::show(engine, &Tab::Issues)?;
        ctx.request_repaint();
    }
    Ok(true)
}
