//! Flow v2 slice 34a: the detail card of the Tool library's list pages: the
//! selected tool's name, one about line, one verdict line, then Geometry,
//! Holder (#7024), Cutting data and "In this document" as value rows, with the side view to
//! scale at the right. The verdict names what was compared (the machine kind)
//! and says no more: no line says that a tool is long enough or free of
//! collision (D33). The card reads the tool and queues nothing.
//! Provenance: our own layout over the SolidCraft kit's sections and value
//! rows (flow v2 design 2.1); no HSMWorks material involved.

use egui::{Ui, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{CheckStatus, Text, check_status_line, section, text, value_row};

use camcraft_app::machine;
use camcraft_app::tools::ToolKind;
use camcraft_app::units::Unit;

use super::shelf_rows::{self as rows, size};
use super::{model, side_view};
use crate::egui_app::browser_tree::kind_name;
use crate::egui_app::library_view;
use crate::state::{State, ToolRow, ToolSource};

/// What the card says with no tool picked.
pub(crate) const NOTHING: &str = "Select a tool to see its sizes.";
/// The caption under the drawing.
pub(crate) const TO_SCALE: &str = "Side view, to scale";
/// What "In this document" says for a tool that the document lacks.
pub(crate) const NOT_YET: &str = "Not in the document yet";
/// What stands in the place of a drawing that cannot be made.
pub(super) const NO_DRAWING: &str = "Tool drawing unavailable. Refresh the list.";
/// The width of the drawing, and the least card that has room for it.
const DRAWING_W: f32 = 170.0;
const WITH_DRAWING: f32 = 400.0;

/// Draw the card for `row`.
pub(super) fn draw(ui: &mut Ui, state: &mut State, source: ToolSource, row: Option<&ToolRow>) {
    let id = row.filter(|_| source == ToolSource::Catalog).map(|r| super::my_tools::star_id(&r.name, r.mine));
    let star = id.as_ref().map(|id| state.session_prefs.library.tool_is_favorite(id));
    let clicked = library_view::card::detail(ui, "tools-detail", star, |ui| match row {
        None => {
            text(ui, NOTHING, Text::Note("tools-nothing"));
        }
        Some(r) => content(ui, state, source, r),
    });
    if clicked && let Some(id) = id {
        super::my_tools::toggle(state, &id);
    }
}

fn content(ui: &mut Ui, state: &State, source: ToolSource, r: &ToolRow) {
    let t = Tokens::get();
    let u = state.units();
    text(ui, &r.name, Text::Heading("tool-name"));
    text(ui, &about(source, r, u), Text::Note("tool-about"));
    verdict(ui, state, r);
    ui.add_space(t.space_4);
    let room = ui.available_rect_before_wrap();
    let drawing = room.width() >= WITH_DRAWING;
    let facts_w = if drawing { room.width() - DRAWING_W - t.space_12 } else { room.width() };
    let bottom = ui
        .allocate_ui(vec2(facts_w, 0.0), |ui| {
            ui.set_width(facts_w);
            sizes(ui, state, source, r);
        })
        .response
        .rect
        .bottom();
    if drawing {
        let Some(m) = model::stored(state, r, source) else {
            text(ui, NO_DRAWING, Text::Note("tool-drawing-missing"));
            return;
        };
        let height = (ui.clip_rect().bottom() - room.top() - t.space_24).clamp(160.0, 300.0);
        let at = egui::Rect::from_min_size(egui::pos2(room.right() - DRAWING_W, room.top()), vec2(DRAWING_W, height + t.space_24));
        library_view::place(ui, "tool-card-drawing", at, |ui| {
            let show = side_view::Show { dims: false, holder: true, flutes: true };
            side_view::draw(ui, &m, u, vec2(DRAWING_W, height), show);
            text(ui, TO_SCALE, Text::Note("tool-scale"));
        });
        ui.advance_cursor_after_rect(egui::Rect::from_min_max(room.min, egui::pos2(room.right(), bottom.max(at.bottom()))));
    }
}

/// The quiet line for a cut that is deeper than the flutes (flow v2 2.6, D33).
#[must_use]
pub(crate) fn flute_line(flutes: f64, depth: f64, u: Unit) -> String {
    format!("flutes {}, the cut is {} deep: the shank goes into the cut", size(flutes, u), size(depth, u))
}

/// The verdict and the sizes, without the name and the drawing.
pub(super) fn facts(ui: &mut Ui, state: &State, source: ToolSource, r: &ToolRow) {
    verdict(ui, state, r);
    sizes(ui, state, source, r);
}

fn sizes(ui: &mut Ui, state: &State, source: ToolSource, r: &ToolRow) {
    let u = state.units();
    geometry(ui, r, u);
    holder(ui, source, r, u);
    // A fact, not a mark (D33): such a tool can be used.
    if let Some(depth) = state.tool_use_depth().filter(|d| *d > r.tool.flute_len + 1e-6) {
        text(ui, &flute_line(r.tool.flute_len, depth, u), Text::Note("tool-flutes"));
    }
    cutting(ui, r, u);
    if source == ToolSource::Catalog && r.name_taken() {
        text(ui, "A different tool has this name in the document. Compare the two before choosing.", Text::Note("tool-clash"));
    } else {
        in_document(ui, state, r);
    }
}
/// "source · kind · unit · vendor".
pub(super) fn about(source: ToolSource, r: &ToolRow, u: Unit) -> String {
    let from = match (source, r.mine) {
        (ToolSource::Document, _) => "In project",
        (_, true) => "My tools",
        (_, false) => "Shipped",
    };
    let vendor = r.tool.catalog.vendor.clone().filter(|v| !v.trim().is_empty());
    [Some(from.to_owned()), Some(kind_name(r.tool.kind).to_owned()), Some(u.suffix().to_owned()), vendor].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// What was compared, and the answer: the kind of the machine and the kind of
/// the tool, nothing else.
fn verdict(ui: &mut Ui, state: &State, r: &ToolRow) {
    let to = rows::target(state);
    let (kind, setup) = (to.machine, &to.words);
    let machine = machine::of(&state.world).1.map(|m| m.model).filter(|m| !m.trim().is_empty());
    let on = machine.unwrap_or_else(|| format!("a {} machine", kind.label()));
    let (words, status) = if let Some(info) = to.operation {
        if rows::fits(r, &to) { (format!("Fits {setup}: a tool for {}", info.label), CheckStatus::Ok) } else { (format!("Not a tool for {}", info.label), CheckStatus::Warning) }
    } else if rows::fits(r, &to) {
        (format!("Fits {setup}: a tool for {on}"), CheckStatus::Ok)
    } else {
        (format!("Not a tool for {on}"), CheckStatus::Warning)
    };
    check_status_line(ui, "tool-verdict", &words, status);
}

fn geometry(ui: &mut Ui, r: &ToolRow, u: Unit) {
    let t = &r.tool;
    let mm = |v: f64| format!("{} {}", size(v, u), u.suffix());
    section(ui, ("tool-geometry", &r.name), "Geometry", true, |ui| {
        value_row(ui, "Diameter", &mm(t.diameter));
        if t.corner_r > 0.0 {
            value_row(ui, "Corner radius", &mm(t.corner_r));
        }
        if t.pitch > 0.0 {
            value_row(ui, "Pitch", &mm(t.pitch));
        }
        if matches!(t.kind, ToolKind::Drill | ToolKind::SpotDrill | ToolKind::CenterDrill | ToolKind::Taper) && t.tip_angle > 0.0 {
            value_row(ui, "Point angle", &format!("{}°", t.tip_angle));
        }
        value_row(ui, "Flute length", &mm(t.flute_len));
        if let Some(z) = t.flutes {
            value_row(ui, "Flutes", &z.to_string());
        }
        if t.shank_d > 0.0 {
            value_row(ui, "Shank", &format!("Ø {}", mm(t.shank_d)));
        }
        if let Some(m) = t.tool_material {
            value_row(ui, "Material", m.label());
        }
    });
}

/// #7024: the holder of a tool of the document or of My tools. A library
/// holder, a drawn profile, another body and no holder each say what they are,
/// and the line under them says what the collision checks read. A shipped tool
/// states no holder.
fn holder(ui: &mut Ui, source: ToolSource, r: &ToolRow, u: Unit) {
    if source == ToolSource::Catalog && !r.mine {
        return;
    }
    let [(name, checks), (gauge, why)] = super::list::holder_words(r, u);
    section(ui, ("tool-holder", &r.name), "Holder", true, |ui| {
        value_row(ui, "Holder", &name).on_hover_text(&checks);
        text(ui, &checks, Text::Note("tool-holder-checks"));
        value_row(ui, "Gauge length", &gauge).on_hover_text(why);
    });
}

fn cutting(ui: &mut Ui, r: &ToolRow, u: Unit) {
    let t = &r.tool;
    section(ui, ("tool-cutting", &r.name), "Cutting data", true, |ui| {
        if t.cutting.is_empty() && t.rpm <= 0.0 && t.feed <= 0.0 {
            text(ui, "None stated", Text::Note("tool-no-cutting"));
        }
        let speeds = |rpm: f64, feed: f64| format!("S {rpm:.0} · F {}", camcraft_app::units::len(feed, u, if u == Unit::Inches { 1 } else { 0 }));
        for row in &t.cutting {
            value_row(ui, row.material.map_or("Unknown", |m| m.label()), &speeds(row.rpm, row.feed));
        }
        if t.cutting.is_empty() && (t.rpm > 0.0 || t.feed > 0.0) {
            value_row(ui, "Any material", &speeds(t.rpm, t.feed));
        }
    });
}

fn in_document(ui: &mut Ui, state: &State, r: &ToolRow) {
    section(ui, ("tool-document", &r.name), "In this document", true, |ui| {
        if !r.in_document {
            text(ui, NOT_YET, Text::Note("tool-not-yet"));
            return;
        }
        let number = r.number.map_or_else(|| "none".to_owned(), |n| format!("T{n}"));
        value_row(ui, "Document number", &number);
        let used = users(state, &r.name);
        value_row(ui, "Used by", &if used.is_empty() { "no operation".to_owned() } else { used.join(", ") });
    });
}

/// The operations of the document that use the tool `name`, in program order.
pub(crate) fn users(state: &State, name: &str) -> Vec<String> {
    camcraft_app::setup::operation_order(&state.world)
        .into_iter()
        .filter(|(_, e)| camcraft_app::model::operation_of(&state.world, e).is_some_and(|op| op.tool == name))
        .map(|(op, _)| op)
        .collect()
}
