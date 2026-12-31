//! #3897 (U6 of #3663), flow v2 slice 34b: the detail card of the Holders
//! page: the machine side (the spindle taper, and whether it is the mounted
//! machine's), the tool side (the clamp and its clamping range), the shape
//! (gauge length, largest and nose diameter), the outline to scale with its
//! dimension lines (`holder_drawing`), and the document tools that use the
//! holder. A shipped holder is read-only; Duplicate in the footer makes a
//! copy that can be edited.
//! Provenance: our own view over `holder_library::HolderEntry` on the
//! SolidCraft kit's sections and value rows; no HSMWorks material involved.

use egui::{Ui, Vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{CheckStatus, Text, check_status_line, checkbox, row, section, text, value_row};

use camcraft_app::holder_library::{Clamp, HolderEntry};
use camcraft_app::tool_body;
use camcraft_app::units::{self, Unit};

use super::holder_shelf::Picked;
use super::holders;
use crate::egui_app::fields::named;
use crate::egui_app::layout::button;
use crate::egui_app::library_view;
use crate::state::State;

#[cfg(test)]
pub(crate) use super::holder_drawing::builds;

/// The heading of the tools that use the holder.
pub(crate) const USED_BY: &str = "Used by";
/// The drawing's dimension toggle.
pub(crate) const DIMS: &str = "Dimensions";
/// What the card says with no holder picked, and of a shipped one.
pub(crate) const NOTHING: &str = "Select a holder to see its sizes.";
pub(crate) const SHIPPED: &str = "Shipped with CamCraft: read-only";
/// The height of the drawing in the card, and of the check over it.
const DRAWING_H: f32 = 210.0;
const HEAD_H: f32 = 32.0;

/// The detail card of the Holders page: the selected holder's facts, the
/// tools that use it and, for a shipped holder, its outline to scale.
pub(super) fn card(ui: &mut Ui, state: &mut State, picked: Option<&Picked>) {
    let mut tool = None;
    library_view::card::detail(ui, "holders-detail", None, |ui| match picked {
        None => {
            text(ui, NOTHING, Text::Note("holders-nothing"));
        }
        Some(Picked::Shipped(name)) => tool = shipped(ui, state, name),
        Some(Picked::Mine(id)) => tool = mine(ui, state, id),
    });
    if let Some(name) = tool {
        crate::egui_app::tool_library_dialog::leave::open_tool(state, &name);
    }
}

/// The shipped holder `name`.
pub(super) fn entry(name: &str) -> Option<HolderEntry> {
    holders::rows().iter().find(|r| r.name == name).map(|r| r.entry)
}

/// "source · taper · unit".
pub(super) fn about(e: &HolderEntry, u: Unit) -> String {
    format!("Shipped · {} · {}", e.taper.map_or(holders::STRAIGHT, |t| t.name), u.suffix())
}

/// The sizes of the shipped holder `name` and the tools that use it. Gives the
/// tool that the user opened.
pub(super) fn sizes(ui: &mut Ui, state: &State, name: &str, e: &HolderEntry) -> Option<String> {
    facts(ui, e, holders::machine_taper(state).as_deref(), state.units());
    used_by(ui, state, &tool_body::tools_using_holder(&state.world, name))
}

/// A shipped holder. Gives the tool that the user opened.
fn shipped(ui: &mut Ui, state: &mut State, name: &str) -> Option<String> {
    let e = entry(name)?;
    let u = state.units();
    text(ui, name, Text::Heading("holder-name"));
    text(ui, &about(&e, u), Text::Note("holder-about"));
    check_status_line(ui, "holder-verdict", SHIPPED, CheckStatus::Ok);
    ui.add_space(Tokens::get().space_4);
    // Keep the entire stepped chuck visible even on a short display.
    let small = |ui: &Ui| Vec2::new(ui.available_width(), DRAWING_H + HEAD_H);
    if matches!(e.clamp, Clamp::DrillChuck { .. }) {
        drawing(ui, state, &e, small(ui));
        return sizes(ui, state, name, &e);
    }
    facts(ui, &e, holders::machine_taper(state).as_deref(), u);
    drawing(ui, state, &e, small(ui));
    used_by(ui, state, &tool_body::tools_using_holder(&state.world, name))
}

/// The outline to scale in `size`, with the check of its dimension lines.
pub(super) fn drawing(ui: &mut Ui, state: &mut State, e: &HolderEntry, size: Vec2) {
    let mut dims = !state.tool_library.as_ref().is_some_and(|v| v.holders.hide_dims);
    let top = ui.cursor().top();
    checkbox(ui, DIMS, &mut dims).on_hover_text("Show the dimension lines of the drawing");
    let head = ui.cursor().top() - top;
    let size = Vec2::new(size.x.max(160.0), (size.y - head).max(100.0));
    super::holder_drawing::outline(ui, e, clamps(e), size, state.units(), dims);
    if let Some(v) = state.tool_library.as_mut() {
        v.holders.hide_dims = !dims;
    }
}

/// A holder of the document. Gives the tool that the user opened.
fn mine(ui: &mut Ui, state: &mut State, id: &str) -> Option<String> {
    let derived = state.component_derived(None);
    let (r, status, users) = derived.rows.iter().find(|(r, _, _)| r.component.id() == id)?;
    let (machine, tool) = super::components::sides(&r.component);
    text(ui, r.component.name(), Text::Heading("holder-name"));
    text(ui, "A holder of this document", Text::Note("holder-about"));
    ui.add_space(Tokens::get().space_4);
    if let Some(shape) = crate::state::shape_of(r)
        && matches!(shape.clamp, camcraft_app::holder_library::ShapeClamp::DrillChuck { .. })
        && let Ok(entry) = shape.entry()
    {
        let size = Vec2::new(ui.available_width(), DRAWING_H + HEAD_H);
        drawing(ui, state, &entry, size);
    }
    section(ui, ("holder-sides", id), "Sides", true, |ui| {
        value_row(ui, "Machine side", &machine);
        value_row(ui, "Tool side", &tool);
        value_row(ui, "Library", super::components::status_text(status));
    });
    used_by(ui, state, users)
}

/// The shank diameters the holder clamps, from and to.
pub(crate) fn clamps(e: &HolderEntry) -> (f64, f64) {
    match e.clamp {
        Clamp::DrillChuck { min_shank, max_shank, .. } => (min_shank, max_shank),
        Clamp::Er(er) => (er.min_bore, er.max_bore),
        Clamp::Weldon { bore, .. } | Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => (bore, bore),
    }
}

pub(crate) fn count(n: usize) -> String {
    if n == 1 { "1 tool".to_owned() } else { format!("{n} tools") }
}

/// The machine side, the tool side and the shape, as value rows.
fn facts(ui: &mut Ui, e: &HolderEntry, machine: Option<&str>, u: Unit) {
    let l = |v: f64| format!("{} {}", units::len(v, u, 2), u.suffix());
    let taper = e.taper.map_or(holders::STRAIGHT, |t| t.name);
    let taper_note = match (e.taper, machine) {
        (Some(t), Some(m)) if m.eq_ignore_ascii_case(t.name) => "the machine's taper".to_owned(),
        (_, Some(m)) => format!("the machine takes {m}"),
        (_, None) => "the machine states no taper".to_owned(),
    };
    section(ui, "holder-facts", "Geometry", true, |ui| {
        value_row(ui, "Spindle taper", &format!("{taper} ({taper_note})"));
        value_row(ui, "Clamp", &holders::clamp_text(e));
        value_row(ui, "Clamping range", &format!("Ø {} {}", holders::range_text(e, u), u.suffix()));
        value_row(ui, "Gauge length", &l(e.gauge_len));
        value_row(ui, "Largest diameter", &l(super::holder_drawing::largest_d(e)));
        value_row(ui, "Nose diameter", &l(e.nose_r() * 2.0));
    });
}

/// The tools that use the holder: a row for each, with its stick-out and
/// gauge length; its button opens the tool in the editor.
fn used_by(ui: &mut Ui, state: &State, users: &[String]) -> Option<String> {
    let u = state.units();
    let refs = tool_body::holder_users(&state.world);
    let mut out = None;
    section(ui, "holder-users", USED_BY, true, |ui| {
        if users.is_empty() {
            text(ui, "No tool of this document uses this holder.", Text::Note("holder-unused"));
        }
        for name in users {
            row(ui, name, |ui| {
                if named(button(ui, "Edit..."), &format!("Edit {name}")).on_hover_text("Edit this tool in this window").clicked() {
                    out = Some(name.clone());
                }
                if let Some((_, r)) = refs.iter().find(|(n, _)| n == name) {
                    let l = |v: f64| units::len(v, u, 2);
                    text(ui, &format!("stick-out {}, gauge {} {}", l(r.projection), l(r.gauge_len + r.projection), u.suffix()), Text::Inline);
                }
            });
        }
    });
    out
}

#[cfg(test)]
#[path = "holder_view_tests.rs"]
mod holder_view_tests;
