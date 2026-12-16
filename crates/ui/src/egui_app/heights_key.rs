//! The heights key card (#5231, revD slice 5): a small card at the view's
//! top-left that lists each height plane of the open operation - a sample
//! of its line in the plane's colour, its name and its value - so the
//! levels read like a map key and not only as tags in the scene.
//!
//! Provenance: our own viewport legend (a key for coloured levels, as on a
//! drawing or a map), written for the revD mockups of this project; no
//! vendor material consulted.
//!
//! View state only: it reads `interact::height_planes` (the draft heights
//! that the scene draws) and writes nothing. The viewport tags show where
//! each plane is. This card shows the operation name and the plane values.

use crate::interact;
use crate::state::State;

/// The accessible name of the card.
pub(crate) const KEY_LABEL: &str = "Heights key";
/// The card's title; the open operation's name follows it. The card shows
/// it in capitals, as revD.
pub(crate) const KEY_TITLE: &str = "Heights";
/// #6441: the note under the rows while a shown operation's cached path is
/// not current. A state word and the action only; the reason is in the
/// Issues card.
pub(crate) const CACHED_NOTE: &str = "Cached path \u{b7} regenerate";
/// The card's inset from the view's left edge.
pub(crate) const INSET: f32 = 10.0;
/// The card's distance from the view's top edge (revD: about 20 px). A
/// folded side card stands above the view, not on it (#5888), so nothing
/// else moves the card down.
pub(crate) const TOP_INSET: f32 = 20.0;
pub(crate) const PAD: f32 = 8.0;
/// The line sample's length and its gap to the row's text.
pub(crate) const SWATCH: f32 = 18.0;
pub(crate) const SWATCH_GAP: f32 = 6.0;
pub(crate) const ROW_GAP: f32 = 3.0;
/// The gap between the name column and the value column.
const COL_GAP: f32 = 16.0;
/// The clear space to the view cube and the pill.
pub(crate) const GAP: f32 = 8.0;

/// One row of the key: the plane's line colour, its name and its value
/// with the document unit ("10.000 mm" style).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub rgb: [f32; 3],
    pub name: String,
    pub value: String,
}

/// The key's rows, top to bottom in the order the planes are listed: no
/// open operation (or a hidden one) gives no rows, and no card.
#[must_use]
pub(crate) fn rows(state: &State) -> Vec<Row> {
    let u = state.units();
    interact::height_planes(state)
        .iter()
        .map(|p| {
            let mut value = crate::height_display::value_with_unit(state, p.z);
            if matches!(p.name, "Bottom" | "Cut")
                && let Some(stock) = state.op_ui.params.floor_stock().filter(|stock| *stock != 0.0)
            {
                value.push_str(" (Floor stock ");
                value.push_str(&camcraft_app::units::len_signed(stock, u, 2));
                value.push(')');
            }
            Row { rgb: p.rgb, name: p.name.to_string(), value }
        })
        .collect()
}

/// The title as painted: capitals, the operation's name after a dot.
#[must_use]
pub(crate) fn title_text(op_name: &str) -> String {
    format!("{KEY_TITLE} \u{b7} {op_name}").to_uppercase()
}

/// The card's colours, from the theme's own tokens so the card follows the
/// theme: a dark card on the dark theme, a light one on the light theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardInk {
    pub fill: egui::Color32,
    pub edge: egui::Color32,
    pub title: egui::Color32,
    pub text: egui::Color32,
}

#[must_use]
pub(crate) fn card_ink(pal: &super::theme::Tokens) -> CardInk {
    CardInk { fill: pal.ink_alt, edge: pal.border, title: pal.text_dim, text: pal.text }
}

/// The x of a value galley of width `w` in a card: its right edge on the
/// card's right padding, so the values line up in one right-aligned column.
#[must_use]
pub(crate) fn value_x(card: egui::Rect, w: f32) -> f32 {
    card.max.x - PAD - w
}

/// The card's rect for a measured title and measured rows (name, value):
/// at the view's top-left, its top at `top` (screen y: revD's inset, or
/// below the left fold pill). None when it would leave the pane, meet the
/// view cube or reach down to the Display pill.
#[must_use]
pub(crate) fn card_rect(
    pane: egui::Rect,
    top: f32,
    title: egui::Vec2,
    rows: &[(egui::Vec2, egui::Vec2)],
    cube: Option<egui::Rect>,
    pill: egui::Rect,
) -> Option<egui::Rect> {
    let name_w = rows.iter().map(|r| r.0.x).fold(0.0_f32, f32::max);
    let value_w = rows.iter().map(|r| r.1.x).fold(0.0_f32, f32::max);
    let rows_h: f32 = rows.iter().map(|r| r.0.y.max(r.1.y) + ROW_GAP).sum();
    let w = 2.0 * PAD + title.x.max(SWATCH + SWATCH_GAP + name_w + COL_GAP + value_w);
    let h = 2.0 * PAD + title.y + ROW_GAP + rows_h;
    let r = egui::Rect::from_min_size(egui::pos2(pane.min.x + INSET, top), egui::vec2(w, h));
    let clear = |o: egui::Rect| !r.expand(GAP).intersects(o);
    let inside = r.max.x <= pane.max.x && r.max.y <= pane.max.y;
    (inside && cube.is_none_or(clear) && clear(pill)).then_some(r)
}

pub(crate) fn rgb8(rgb: [f32; 3]) -> egui::Color32 {
    let c = |v: f32| (v * 255.0).clamp(0.0, 255.0) as u8;
    egui::Color32::from_rgb(c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

/// Paint the card over the view `pane` and return its rect, or None when
/// no operation is open or the pane has no room for it.
pub(crate) fn paint(
    ui: &egui::Ui,
    pane: egui::Rect,
    state: &State,
    cube: Option<egui::Rect>,
    pill: egui::Rect,
    font: &egui::FontId,
) -> Option<egui::Rect> {
    let rows = rows(state);
    if rows.is_empty() {
        return None;
    }
    let pal = super::theme::current();
    let ink = card_ink(&pal);
    let lay = |t: String, c: egui::Color32| ui.ctx().fonts_mut(|f| f.layout_no_wrap(t, font.clone(), c));
    let title = lay(title_text(&state.op_ui.name), ink.title);
    let cells: Vec<_> = rows.iter().map(|r| (lay(r.name.clone(), ink.text), lay(r.value.clone(), ink.text))).collect();
    let mut sizes: Vec<_> = cells.iter().map(|(n, v)| (n.size(), v.size())).collect();
    // #6441: one more line under the rows, in the name column.
    let note = crate::path_stale::shown_stale_path(state).then(|| {
        let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
        (lay(CACHED_NOTE.to_owned(), warn), warn)
    });
    if let Some((n, _)) = &note {
        sizes.push((n.size(), egui::Vec2::ZERO));
    }
    let top = pane.top() + TOP_INSET;
    let card = card_rect(pane, top, title.size(), &sizes, cube, pill)?;
    let painter = ui.painter_at(pane);
    let radius = f32::from(pal.radius_window);
    painter.rect_filled(card, radius, ink.fill);
    painter.rect_stroke(card, radius, egui::Stroke::new(1.0, ink.edge), egui::StrokeKind::Inside);
    let mut y = card.min.y + PAD;
    let x = card.min.x + PAD;
    let title_h = title.size().y;
    painter.galley(egui::pos2(x, y), title, ink.title);
    y += title_h + ROW_GAP;
    for (row, (name, value)) in rows.iter().zip(cells) {
        let h = name.size().y.max(value.size().y);
        let mid = y + h * 0.5;
        painter.line_segment(
            [egui::pos2(x, mid), egui::pos2(x + SWATCH, mid)],
            egui::Stroke::new(2.0, rgb8(row.rgb)),
        );
        painter.galley(egui::pos2(x + SWATCH + SWATCH_GAP, y), name, ink.text);
        let vx = value_x(card, value.size().x);
        painter.galley(egui::pos2(vx, y), value, ink.text);
        y += h + ROW_GAP;
    }
    if let Some((n, warn)) = note {
        painter.galley(egui::pos2(x + SWATCH + SWATCH_GAP, y), n, warn);
    }
    // Hover only: the viewport under the card keeps its pointer.
    let resp = ui.interact(card, ui.scope_id().with("viewport_heights_key"), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, KEY_LABEL));
    Some(card)
}

#[cfg(test)]
#[path = "heights_key_tests.rs"]
mod tests;
