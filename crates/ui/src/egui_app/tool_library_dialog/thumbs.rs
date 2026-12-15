//! #3897 (U6 of #3663): the small drawing at the start of each row of the
//! tool list, as in the #3663 mock-up: the cutter and the shank to scale
//! in a fixed cell, the cutting band lighter than the shank. Display only.
//! Frame cost (`crates/ui/AGENTS.md`): the shapes of a drawing are built
//! when the tool value or the drawing's theme inks change and kept by the
//! tool's name; a still frame only moves the kept shapes to the row
//! (`builds` is the counter).
//! Provenance: our own drawing over `Tool::profile`, as the tool page's
//! side drawing (`tool_preview::paint`); no HSMWorks material involved.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use egui::{Color32, Pos2, Sense, Shape, Stroke, Ui, Vec2};

use camcraft_app::tools::Tool;

/// The cell of one drawing, logical px.
pub(crate) const CELL: Vec2 = Vec2::new(26.0, 44.0);
/// #4456: the height of the holder block above the shank, logical px.
const HOLDER_H: f32 = 12.0;
/// More kept drawings than this clears the store (a long catalog scroll).
const KEEP: usize = 512;

/// The theme inks of a drawing: the cutting band, then the shank.
#[derive(Clone, Copy, PartialEq)]
struct Inks {
    cut: Color32,
    shank: Color32,
    holder: Color32,
}

impl Inks {
    fn current() -> Self {
        let t = crate::egui_app::theme::current();
        Self { cut: t.thumb_flute, shank: t.tool_shank, holder: t.tool_model_holder }
    }
}

/// One kept drawing: the tool and the inks it was built from and its
/// shapes, placed in a cell whose top-left corner is the origin.
struct Kept {
    tool: Tool,
    holder: bool,
    inks: Inks,
    shapes: Rc<Vec<Shape>>,
}

thread_local! {
    static KEPT: RefCell<HashMap<String, Kept>> = RefCell::new(HashMap::new());
    static BUILDS: Cell<u64> = const { Cell::new(0) };
}

/// The drawings built on this thread - a still frame adds none.
#[cfg(test)]
pub(crate) fn builds() -> u64 {
    BUILDS.with(Cell::get)
}

/// The drawing of `tool` (row `name`) in a new cell of the row; `holder`
/// adds the holder block above the shank (#4456). #5960: the kit table's
/// rows have one height, so a lower cell draws the kept shapes scaled down
/// to it (never up).
pub(super) fn draw(ui: &mut Ui, name: &str, tool: &Tool, holder: bool) {
    let room = ui.available_height();
    let scale = if room.is_finite() { (room / CELL.y).clamp(0.1, 1.0) } else { 1.0 };
    let (rect, _) = ui.allocate_exact_size(CELL * scale, Sense::hover());
    let shapes = shapes_of(name, tool, holder);
    let to = egui::emath::TSTransform::new(rect.min.to_vec2(), scale);
    ui.painter().extend(shapes.iter().cloned().map(|mut s| {
        s.transform(to);
        // The transform scales a line's width too: keep the thin line of
        // a tool without a size one point wide (`scale` is at least 0.1).
        if let Shape::LineSegment { stroke, .. } = &mut s {
            stroke.width /= scale;
        }
        s
    }));
}

/// The kept shapes of `name`, built again only when its tool or the
/// theme inks changed.
fn shapes_of(name: &str, tool: &Tool, holder: bool) -> Rc<Vec<Shape>> {
    let inks = Inks::current();
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if let Some(kept) = k.get(name)
            && kept.tool == *tool
            && kept.holder == holder
            && kept.inks == inks
        {
            return Rc::clone(&kept.shapes);
        }
        BUILDS.with(|b| b.set(b.get().saturating_add(1)));
        if k.len() >= KEEP {
            k.clear();
        }
        let shapes = Rc::new(build(tool, holder, inks));
        k.insert(name.to_owned(), Kept { tool: tool.clone(), holder, inks, shapes: Rc::clone(&shapes) });
        shapes
    })
}

/// The cutter and the shank, tip down, to scale in the cell, with a holder
/// block above them when `holder` (#4456; the block is a mark, not to
/// scale). A tool without a size draws one thin line.
fn build(t: &Tool, holder: bool, inks: Inks) -> Vec<Shape> {
    let outline = Tool { holder_len: 0.0, ..t.clone() }.profile();
    let ok = |&(z, r): &(f64, f64)| z.is_finite() && r.is_finite();
    let r_max = outline.iter().filter(|q| ok(q)).map(|q| q.1).fold(0.0f64, f64::max);
    let z_max = outline.iter().filter(|q| ok(q)).map(|q| q.0).fold(0.0f64, f64::max);
    let axis = CELL.x * 0.5;
    if r_max <= 0.0 || z_max <= 0.0 {
        return vec![Shape::line_segment([Pos2::new(axis, 2.0), Pos2::new(axis, CELL.y - 2.0)], Stroke::new(1.0, inks.shank))];
    }
    let room = if holder { CELL.y - 2.0 - HOLDER_H } else { CELL.y - 2.0 };
    let scale = ((CELL.x * 0.5 - 2.0) / (2.0 * r_max as f32)).min(room / z_max as f32).max(f32::EPSILON);
    let base = CELL.y - 1.0;
    let at = |z: f64, r: f64| Pos2::new(axis + r as f32 * scale, base - z as f32 * scale);
    let flute = t.flute_len.max(0.0);
    let mut out = Vec::new();
    // One convex slice for each outline pair, as the tool page's drawing.
    for w in outline.windows(2) {
        let ((z0, r0), (z1, r1)) = (w[0], w[1]);
        if !(ok(&w[0]) && ok(&w[1])) || z1 <= z0 {
            continue;
        }
        let fill = if (z0 + z1) * 0.5 < flute { inks.cut } else { inks.shank };
        out.push(Shape::convex_polygon(vec![at(z0, -r0), at(z0, r0), at(z1, r1), at(z1, -r1)], fill, Stroke::NONE));
    }
    if holder {
        let top = base - z_max as f32 * scale;
        let half = (r_max as f32 * scale).max(2.0) * 1.8;
        let half = half.min(CELL.x * 0.5 - 1.0);
        out.push(Shape::convex_polygon(
            vec![Pos2::new(axis - half, top - HOLDER_H), Pos2::new(axis + half, top - HOLDER_H), Pos2::new(axis + half, top), Pos2::new(axis - half, top)],
            inks.holder,
            Stroke::NONE,
        ));
    }
    out
}

#[cfg(test)]
#[path = "thumbs_tests.rs"]
mod tests;
