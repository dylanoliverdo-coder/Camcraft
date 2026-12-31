//! #3894 (U3 of #3663): the to-scale side view of the tool library
//! window - the tool page's side drawing (`tool_preview::paint`, #2002)
//! at the size of the editor, with dimension lines: the diameter, the
//! flute length, the shank, the stick-out, the gauge length and the
//! holder's diameter and length. No flute helix is painted. Display only.
//! #3897 (U6): the preview's toggles hide the dimension lines (`dims`)
//! and the holder (`holder`: the cutter and the shank alone, and no holder
//! dimension).
//! #3943 review: the dimension room gives way before the drawing - a thin
//! border without the lines, and a room that shrinks on a narrow preview,
//! so the drawing keeps [`MIN_DRAW`] ([`margins`]).
//! #4336 (U10): the side view is the editor's default view. It draws the
//! flutes as the visible groove lines (`ToolModel::flute_lines`, the
//! Flutes toggle), the spindle nose as a dashed outline above the gauge
//! line with the holder's name, and states that it is to scale. All of it
//! comes from the cached model: a still frame builds nothing.
//! Provenance: our own drawing after general technical-drawing practice
//! (extension lines, a dimension line with end ticks, the value beside
//! it); no HSMWorks material involved.

use std::cell::Cell;

use egui::{Align2, Color32, FontId, Painter, Pos2, Sense, Shape, Stroke, Ui, Vec2};

use camcraft_app::units::{self, Unit};

use super::model::ToolModel;
use crate::egui_app::tool_model_view::tool_ground;
use crate::egui_app::tool_preview::{self, Scale};

fn note_ink() -> Color32 {
    crate::egui_app::theme::current().tool_note
}
fn dim_ink() -> Color32 {
    crate::egui_app::theme::current().tool_dim
}
/// Room around the drawing for the dimension columns and their values.
const LEFT: f32 = 112.0;
const RIGHT: f32 = 120.0;
const TOP: f32 = 30.0;
const BOTTOM: f32 = 26.0;
/// The least width and height that the drawing keeps in its area: the
/// dimension room gives way first (#3943 review).
pub(crate) const MIN_DRAW: f32 = 96.0;
/// The border around the drawing when the dimension lines are off.
const BARE: f32 = 8.0;
/// The gap between the drawing and a dimension line, and between two lines.
const GAP: f32 = 12.0;
/// #4336: the room above the gauge line for the spindle nose outline.
const NOSE_H: f32 = 30.0;
/// #4336: the spindle nose outline is this much wider than the holder.
const NOSE_W: f64 = 1.6;
/// #4336: the corner note, and the spindle nose's label.
pub(crate) const TO_SCALE: &str = "to scale";
pub(crate) const NOSE: &str = "spindle nose";

/// What the side view draws besides the steel (#3897).
#[derive(Clone, Copy, Debug)]
pub(super) struct Show {
    pub dims: bool,
    pub holder: bool,
    /// #4336: the flute lines on the cutter.
    pub flutes: bool,
}

thread_local! {
    /// The drawings painted on this thread and the size of the last one.
    static DRAWN: Cell<(u64, Vec2)> = const { Cell::new((0, Vec2::ZERO)) };
}

/// The side drawings painted on this thread (an early return adds none)
/// and the size of the last drawing, without its dimension room.
#[cfg(test)]
pub(crate) fn drawn() -> (u64, Vec2) {
    DRAWN.with(Cell::get)
}

/// The side view of `m` in a `size` area.
pub(super) fn draw(ui: &mut Ui, m: &ToolModel, u: Unit, size: Vec2, show: Show) {
    let (resp, painter) = ui.allocate_painter(size, Sense::hover());
    let rect = resp.rect;
    painter.rect_filled(rect, 4.0, tool_ground());
    let (lo, hi) = margins(rect.size(), show.dims);
    let mut inner = egui::Rect::from_min_max(rect.min + lo, rect.max - hi);
    // #4336: room for the spindle nose above the holder, when it fits.
    let nose = show.holder && m.dims.holder.is_some() && inner.height() >= MIN_DRAW + 2.0 * NOSE_H;
    if nose {
        inner.min.y += NOSE_H;
    }
    if inner.width() < 20.0 || inner.height() < 20.0 {
        return;
    }
    let bands: &[(f64, f64, f64)] = if show.holder { &m.bands } else { &[] };
    let Some(s) = tool_preview::paint(&painter, inner, &m.tool, Some(bands), Some(&m.steel)) else {
        return;
    };
    DRAWN.with(|d| d.set((d.get().0.saturating_add(1), inner.size())));
    painter.text(rect.right_top() + Vec2::new(-6.0, 6.0), Align2::RIGHT_TOP, format!("{TO_SCALE} · {}", u.suffix()), font(), note_ink());
    if show.flutes {
        flutes(&painter, &s, m);
    }
    let mut labels = Labels { bounds: rect, placed: Vec::new() };
    if nose {
        spindle_nose(&painter, &mut labels, &s, m, rect.top() + 4.0);
    }
    if show.dims {
        painter.text(rect.min + Vec2::new(6.0, 6.0), Align2::LEFT_TOP, format!("dimensions in {}", u.suffix()), font(), note_ink());
        dims(&painter, &mut labels, &s, m, u, show.holder);
    }
}

/// #4336: the visible groove lines of the flutes, thin, in the dark ground
/// ink over the light steel.
fn flutes(p: &Painter, s: &Scale, m: &ToolModel) {
    let stroke = Stroke::new(1.0, tool_ground());
    for line in &m.flute_lines {
        let pts: Vec<Pos2> = line.iter().map(|&(z, x)| s.at(z, x)).filter(|q| q.x.is_finite() && q.y.is_finite()).collect();
        if pts.len() > 1 {
            p.add(Shape::line(pts, stroke));
        }
    }
}

/// #4336: the spindle nose as a dashed outline above the gauge line (not
/// to scale: only its face is), with its label and the holder's name.
fn spindle_nose(p: &Painter, labels: &mut Labels, s: &Scale, m: &ToolModel, top: f32) {
    let Some((hd, _)) = m.dims.holder else {
        return;
    };
    let face = s.at(m.dims.gauge, 0.0).y;
    let hw = hd.max(0.0) * 0.5 * NOSE_W;
    // A wide holder in a narrow drawing: the outline ends at its edges.
    let l = s.at(m.dims.gauge, -hw).x.max(labels.bounds.left() + 3.0);
    let r = s.at(m.dims.gauge, hw).x.min(labels.bounds.right() - 3.0);
    let top = top.max(face - NOSE_H).min(face - 8.0);
    if ![face, l, r, top].iter().all(|v| v.is_finite()) || r - l < 4.0 {
        return;
    }
    let corners = [Pos2::new(l, face), Pos2::new(l, top), Pos2::new(r, top), Pos2::new(r, face), Pos2::new(l, face)];
    p.extend(Shape::dashed_line(&corners, Stroke::new(1.0, note_ink()), 4.0, 3.0));
    // Beside the outline; inside it where the drawing has no room beside it,
    // so the word never crosses the dashed line.
    let word = p.layout_no_wrap(NOSE.to_owned(), font(), note_ink()).size().x;
    let (x, align) = if r + 12.0 + word <= labels.bounds.right() { (r + 10.0, Align2::LEFT_CENTER) } else { (r - 6.0, Align2::RIGHT_CENTER) };
    labels.put(p, Pos2::new(x, (top + face) * 0.5), align, NOSE.to_owned());
    // A long name can sit above the outline if it clears the unit labels.
    let room = |name: &str| l - 6.0 - p.layout_no_wrap(name.to_owned(), font(), note_ink()).size().x >= labels.bounds.left();
    if let Some(name) = m.holder_name.as_ref().filter(|n| room(n)) {
        labels.put(p, Pos2::new(l - 4.0, (top + face) * 0.5), Align2::RIGHT_CENTER, name.clone());
    } else if let Some(name) = &m.holder_name
        && top - labels.bounds.top() >= 38.0
        && p.layout_no_wrap(name.clone(), font(), note_ink()).size().x <= labels.bounds.width() - 8.0
    {
        labels.put(p, Pos2::new(labels.bounds.center().x, top - 4.0), Align2::CENTER_BOTTOM, name.clone());
    }
}

/// The room left and above (`.0`) and right and below (`.1`) the drawing
/// in an area of `size`. Without the dimension lines it is a thin border.
/// With them it is the full dimension room while the drawing keeps
/// [`MIN_DRAW`] (and 40 % of a wider area); on a narrower area the room
/// shrinks in proportion, and the painter clips the values at the edge.
pub(crate) fn margins(size: Vec2, dims: bool) -> (Vec2, Vec2) {
    if !dims {
        return (Vec2::splat(BARE), Vec2::splat(BARE));
    }
    let k = |room: f32, want: f32| ((room - MIN_DRAW.max(room * 0.4)) / want).clamp(0.0, 1.0);
    let (kx, ky) = (k(size.x, LEFT + RIGHT), k(size.y, TOP + BOTTOM));
    (Vec2::new(LEFT * kx, TOP * ky), Vec2::new(RIGHT * kx, BOTTOM * ky))
}

fn font() -> FontId {
    FontId::proportional(11.0)
}

/// #4456: the dimension values. Each one is placed inside `bounds` (the
/// whole drawing area) and below any value placed before it that it
/// would cover, so no value is clipped or drawn over another.
struct Labels {
    bounds: egui::Rect,
    placed: Vec<egui::Rect>,
}

impl Labels {
    fn put(&mut self, p: &Painter, pos: Pos2, align: Align2, text: String) {
        if !(pos.x.is_finite() && pos.y.is_finite()) {
            return;
        }
        let galley = p.layout_no_wrap(text, font(), note_ink());
        let mut r = align.anchor_size(pos, galley.size());
        let b = self.bounds;
        if r.left() < b.left() + 2.0 {
            r = r.translate(Vec2::new(b.left() + 2.0 - r.left(), 0.0));
        }
        if r.right() > b.right() - 2.0 {
            r = r.translate(Vec2::new(b.right() - 2.0 - r.right(), 0.0));
        }
        for _ in 0..8 {
            let Some(o) = self.placed.iter().find(|o| o.intersects(r)) else {
                break;
            };
            r = r.translate(Vec2::new(0.0, o.bottom() - r.top() + 1.0));
        }
        if r.bottom() > b.bottom() - 1.0 {
            r = r.translate(Vec2::new(0.0, b.bottom() - 1.0 - r.bottom()));
        }
        self.placed.push(r);
        p.galley(r.min, galley, note_ink());
    }
}

fn dims(p: &Painter, labels: &mut Labels, s: &Scale, m: &ToolModel, u: Unit, holder: bool) {
    let d = &m.dims;
    let len = |v: f64| units::len(v, u, 2);
    let bands: &[(f64, f64, f64)] = if holder { &m.bands } else { &[] };
    let r_max = m.steel.iter().map(|q| q.1).chain(bands.iter().map(|b| b.2)).filter(|r| r.is_finite()).fold(0.0, f64::max);
    // The diameter under the tip.
    let r = d.diameter.max(0.0) * 0.5;
    let y = s.base_y + GAP;
    horizontal(p, labels, s.at(0.0, -r), s.at(0.0, r), y, format!("Ø {}", len(d.diameter)));
    // Right: the flute length, then the shank above it; values right.
    let xr = s.at(0.0, r_max).x + GAP;
    let zs = d.flute_len + d.shank_len;
    for (z0, z1, text) in [
        (0.0, d.flute_len, format!("flute {}", len(d.flute_len))),
        (d.flute_len, zs, format!("shank Ø {} × {}", len(d.shank_d), len(d.shank_len))),
    ] {
        if let Some(mid) = vertical(p, s, xr, z0, z1, true) {
            labels.put(p, Pos2::new(xr + 4.0, mid), Align2::LEFT_CENTER, text);
        }
    }
    // Left: the stick-out (tip to holder face) and, outside it, the gauge
    // length (tip to holder top); both values left of the two lines.
    let xl = s.at(0.0, -r_max).x - GAP;
    let xt = xl - GAP - 4.0;
    if let Some(mid) = vertical(p, s, xl, 0.0, d.stick_out, false) {
        labels.put(p, Pos2::new(xt, mid), Align2::RIGHT_CENTER, format!("stick-out {}", len(d.stick_out)));
    }
    if let Some((hd, hl)) = d.holder.filter(|_| holder) {
        if vertical(p, s, xl - GAP, 0.0, d.gauge, false).is_some() {
            // Under the gauge line, beside the holder: over it stands the
            // spindle nose with the holder's name.
            let y = s.at(d.gauge, 0.0).y + 8.0;
            labels.put(p, Pos2::new(xt, y), Align2::RIGHT_CENTER, format!("gauge length {}", super::assembly_group::short(d.gauge, u)));
        }
        // The holder's size stands right of it, as the shank's: over the gauge
        // line it crossed the outline of the spindle nose.
        let short = |v: f64| super::assembly_group::short(v, u);
        let mid = s.at(d.gauge - hl * 0.5, 0.0).y;
        labels.put(p, Pos2::new(xr + 4.0, mid), Align2::LEFT_CENTER, format!("holder Ø {} × {}", short(hd), short(hl)));
    }
}

/// A horizontal dimension between the x of `a` and `b` at height `y`, its value
/// under it, with extension lines from the two points.
fn horizontal(p: &Painter, labels: &mut Labels, a: Pos2, b: Pos2, y: f32, text: String) {
    if !(a.x.is_finite() && b.x.is_finite() && y.is_finite()) || (b.x - a.x).abs() < 1.0 {
        return;
    }
    let thin = Stroke::new(0.5, dim_ink());
    p.line_segment([a, Pos2::new(a.x, y)], thin);
    p.line_segment([b, Pos2::new(b.x, y)], thin);
    line_with_ticks(p, Pos2::new(a.x, y), Pos2::new(b.x, y));
    labels.put(p, Pos2::new((a.x + b.x) * 0.5, y + 2.0), Align2::CENTER_TOP, text);
}

/// A vertical dimension line from height `z0` to `z1` at screen `x`, with
/// extension lines toward the drawing (it stands right of the drawing when
/// `right`). Gives the screen height of its middle, for the value.
fn vertical(p: &Painter, s: &Scale, x: f32, z0: f64, z1: f64, right: bool) -> Option<f32> {
    if !(z0.is_finite() && z1.is_finite() && x.is_finite()) || z1 - z0 <= 0.0 {
        return None;
    }
    let (y0, y1) = (s.at(z0, 0.0).y, s.at(z1, 0.0).y);
    let thin = Stroke::new(0.5, dim_ink());
    let toward = if right { x - GAP * 0.75 } else { x + GAP * 0.75 };
    p.line_segment([Pos2::new(toward, y0), Pos2::new(x, y0)], thin);
    p.line_segment([Pos2::new(toward, y1), Pos2::new(x, y1)], thin);
    line_with_ticks(p, Pos2::new(x, y0), Pos2::new(x, y1));
    Some((y0 + y1) * 0.5)
}

/// The dimension line with a short slanted tick at each end.
fn line_with_ticks(p: &Painter, a: Pos2, b: Pos2) {
    let stroke = Stroke::new(1.0, dim_ink());
    p.line_segment([a, b], stroke);
    let t = Vec2::new(3.0, -3.0);
    for q in [a, b] {
        p.line_segment([q - t, q + t], stroke);
    }
}
