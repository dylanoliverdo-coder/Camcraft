//! #3898 (U7 of #3663): the component stack of the tool open in the tool
//! library window - the spindle-side chain (holder, adapter or cutter
//! body, insert or solid tool) as ISO 13399 links of the document's
//! component table, each with its port, its turn about Z and its
//! stick-out, and its library status. "Add component" offers only the
//! parts that fit the last holding part (`component_fit::compatible_children`),
//! or the holding parts for an empty stack. The links are the window's
//! own draft (`StackDraft`); "Apply stack" lands them as one undoable
//! `SetToolAssembly`, which derives the tool's record and body in the
//! same step; "Detach to standalone tool" clears the stack and keeps the
//! tool as it is. A lathe tool (turning, groove, thread, form) has the
//! same group: its empty stack offers only a lathe holder or a boring
//! bar, then the inserts that fit the holder's seat, and the lathe side
//! of the resolver (#3643, #4278) builds it. Under the rows the group
//! shows, read-only, what the resolver gives for the shown stack: the
//! gauge length, the cutting diameter and the corner radius (for a lathe
//! tool: gauge length 0, the insert's inscribed circle as the diameter,
//! the nose radius, the orientation and the overhang of the innermost bar
//! in a bore), or its refusal by name. "Swap" on an
//! applied stack offers, for one row, only the parts with which the whole
//! stack still resolves, and lands the new stack as one undoable
//! `SetToolAssembly`. Frame cost: State keeps the offer, the values, the
//! swap lists and the rows (`state_component_views`), keyed on the
//! component table, the stacks, the library read, the tool's record and
//! the draft; a still frame builds nothing.
//! Provenance: our own group over our own component commands; no
//! HSMWorks material involved.

use egui::{RichText, Ui};

use camcraft_app::model;
use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;
use camcraft_app::tool_body::LATHE_HELD;

#[cfg(test)]
pub(crate) use crate::state::candidates;
use crate::egui_app::fields::numeric::{Field, add};
use crate::state::{ComponentAction, StackDraft, StackValues, State, SwapOffer};

pub(crate) const HEADING: &str = "Component stack";
pub(crate) const ADD: &str = "Add component";
pub(crate) const REMOVE: &str = "Remove last component";
pub(crate) const APPLY: &str = "Apply stack";
pub(crate) const DETACH: &str = "Detach to standalone tool";
/// The state word of a stack that the resolver refuses (#6300); the reasons are its hover text.
pub(crate) const DOES_NOT_RESOLVE: &str = "Stack does not resolve";
/// The labels of the derived values under the rows.
pub(crate) const GAUGE: &str = "Gauge length";
pub(crate) const DIAMETER: &str = "Cutting diameter";
pub(crate) const CORNER: &str = "Corner radius";
/// The labels of a lathe stack's derived values (#3643).
pub(crate) const INSCRIBED: &str = "Inscribed circle (diameter)";
pub(crate) const NOSE: &str = "Nose radius";
pub(crate) const ORIENTATION: &str = "Orientation";
pub(crate) const OVERHANG: &str = "Overhang";
/// The hover text of the stick-out field: a spindle tool, a lathe tool.
pub(crate) const STICKOUT_HOVER: &str = "from the holder's port to the cutting tip; 0: home on the bore stop";
pub(crate) const LATHE_OVERHANG_HOVER: &str =
    "a bar or adapter in a bore: its overhang from the nose face of the bore to the cutting point; 0: on the bore stop";

/// The label of row `name`'s swap menu.
#[must_use]
pub(crate) fn swap_label(name: &str) -> String {
    format!("Swap {name}…")
}
const HEADS: [&str; 6] = ["#", "Component", "Port", "Turn (°)", "Stick-out (mm)", "Library"];

pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    ui.add_space(6.0);
    ui.separator();
    ui.strong(HEADING);
    let name = state.tool_ui.name.clone();
    let Some(entity) = model::find_by_name(&state.world, &name) else {
        return;
    };
    let stored = ta::assembly_of(&state.world, &entity).map(|a| a.0);
    let doc = state.doc_version;
    let mut draft = match state.tool_library.as_ref().and_then(|v| v.stack.clone()) {
        Some(d) if d.tool == name && d.synced == doc => d,
        _ => StackDraft { tool: name.clone(), synced: doc, links: stored.clone().unwrap_or_default() },
    };
    let derived = state.component_derived(None);
    let current = model::tool_of(&state.world, &entity);
    let lathe = current.as_ref().is_some_and(|t| LATHE_HELD.contains(&t.kind));
    let view = state.component_stack_view(&name, current.as_ref(), &draft.links);
    // A swap lands a whole stack: it is offered on the applied stack only.
    let applied = stored.as_ref() == Some(&draft.links);
    let mut edit = None;
    let mut swap: Option<Vec<AssemblyLink>> = None;
    if draft.links.is_empty() {
        ui.weak("No component stack: the tool is standalone.");
    } else {
        egui::Grid::new("tool_library_stack").striped(true).show(ui, |ui| {
            let columns = HEADS.map(|h| ui.label(RichText::new(h).strong()).id);
            ui.label("");
            ui.end_row();
            for (i, link) in draft.links.iter_mut().enumerate() {
                let row = derived.rows.iter().find(|(r, _, _)| r.component.id() == link.component);
                ui.label(i.saturating_add(1).to_string());
                let component = ui.label(row.map_or_else(|| format!("{} (not in the document)", link.component), |(r, _, _)| r.component.name().to_owned()));
                match link.mount.as_mut() {
                    Some(m) => {
                        ui.label(m.port.clone().unwrap_or_else(|| "-".to_owned()));
                        // #5038: the seam's commit policy - focus without typing writes nothing.
                        add(ui, &mut m.z_rot_deg, -360.0..=360.0, Field::new(1.0))
                            .labelled_by(columns[3])
                            .labelled_by(component.id);
                        let mut p = m.projection_mm.unwrap_or(0.0);
                        add(ui, &mut p, 0.0..=1000.0, Field::new(0.5))
                            .labelled_by(columns[4])
                            .labelled_by(component.id)
                            .on_hover_text(if lathe { LATHE_OVERHANG_HOVER } else { STICKOUT_HOVER });
                        m.projection_mm = (p > 0.0).then_some(p);
                    }
                    None => {
                        ui.label("spindle");
                        ui.label("-");
                        ui.label("-");
                    }
                }
                ui.label(row.map_or("-", |(_, s, _)| super::components::status_text(s)));
                ui.horizontal(|ui| {
                    if let Some((r, _, users)) = row
                        && ui
                            .small_button(format!("Edit {}", r.component.name()))
                            .on_hover_text(format!("edit this shared component: {} tool(s) use it", users.len()))
                            .clicked()
                    {
                        edit = Some(link.component.clone());
                    }
                    if let Some((r, _, _)) = row {
                        swap_menu(ui, r.component.name(), applied, view.swaps.get(i).map_or(&[][..], Vec::as_slice), &mut swap);
                    }
                });
                ui.end_row();
            }
        });
    }
    // The warnings and the resolver's refusal are the hover text of a state
    // word (#6300): a draft stack is no issue of the document.
    let (failed, warned) = values_row(ui, state, view.values.as_ref(), applied);
    if failed {
        super::super::issues_card::tool_library_reasons::word(ui, state, true, DOES_NOT_RESOLVE);
    }
    if warned {
        super::super::issues_card::tool_library_reasons::word(ui, state, false, super::super::issues_card::tool_library_reasons::WARNING);
    }
    let offer = &view.offer;
    let mut add = None;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(ADD);
        egui::ComboBox::from_id_salt("tool_library_stack_add")
            .selected_text(if offer.is_empty() { "nothing fits" } else { "choose a part" })
            .show_ui(ui, |ui| {
                for (i, (text, _)) in offer.iter().enumerate() {
                    if ui.selectable_label(false, text).clicked() {
                        add = Some(i);
                    }
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text("the document's components that fit; add parts to the document on the My library page");
        if ui.add_enabled(!draft.links.is_empty(), egui::Button::new(REMOVE)).clicked() {
            draft.links.pop();
        }
    });
    if let Some((_, link)) = add.and_then(|i| offer.get(i)) {
        draft.links.push(link.clone());
    }
    let mut ask = swap.map(|links| ComponentAction::SetStack { tool: name.clone(), links: Some(links) });
    ui.horizontal_wrapped(|ui| {
        let changed = Some(&draft.links) != stored.as_ref() && !draft.links.is_empty();
        if ui
            .add_enabled(changed, egui::Button::new(APPLY))
            .on_hover_text("build the tool from this stack: its record and holder body follow (one undo step)")
            .clicked()
        {
            ask = Some(ComponentAction::SetStack { tool: name.clone(), links: Some(draft.links.clone()) });
        }
        if ui
            .add_enabled(stored.is_some(), egui::Button::new(DETACH))
            .on_hover_text("drop the stack; the tool keeps its record and body as they are (one undo step)")
            .clicked()
        {
            ask = Some(ComponentAction::SetStack { tool: name.clone(), links: None });
        }
    });
    if let Some(v) = state.tool_library.as_mut() {
        v.stack = Some(draft);
    }
    if let Some(a) = ask {
        state.queue_component(a);
    }
    if let Some(id) = edit {
        super::component_edit::open(state, &id);
    }
}

/// Row `name`'s swap menu on SolidCraft's kit menu (#5959): the
/// replacements with which the stack still resolves; a pick sets `swap` to
/// the whole new stack.
fn swap_menu(ui: &mut Ui, name: &str, applied: bool, offers: &[SwapOffer], swap: &mut Option<Vec<AssemblyLink>>) {
    let enabled = applied && !offers.is_empty();
    let r = ui
        .add_enabled_ui(enabled, |ui| {
            ui.button(swap_label(name))
                .on_hover_text("put a part that fits in this place; the stack is built again (one undo step)")
                .on_disabled_hover_text(if applied { "no other part in the document fits here" } else { "apply or undo the stack edits first" })
        })
        .inner;
    if !r.clicked() && !solidcraft_ui_kit::Menu::response_is_open(&r) {
        return;
    }
    let items: Vec<solidcraft_ui_kit::Item> =
        offers.iter().enumerate().map(|(k, (text, _))| solidcraft_ui_kit::Item::action(&k.to_string(), text, "")).collect();
    let pick = solidcraft_ui_kit::Menu::button_items(&r, &items).and_then(|item| item.id.parse::<usize>().ok());
    if let Some((_, links)) = pick.and_then(|k| offers.get(k)) {
        *swap = Some(links.clone());
    }
}

/// The overhang label of a lathe stack (#3643): mm, and the ratio to the
/// bar's diameter when its shank is round.
pub(crate) fn overhang_text(overhang: Option<(f64, Option<f64>)>) -> Option<String> {
    let (mm, ratio) = overhang?;
    Some(match ratio {
        Some(r) => format!("{OVERHANG}: {mm:.3} mm ({r:.1} x D)"),
        None => format!("{OVERHANG}: {mm:.3} mm"),
    })
}

/// Non-blocking overhang/grip warning for the innermost bore seat (#5828).
pub(crate) fn overhang_warning_text(seat: Option<(f64, f64, Option<f64>)>) -> Option<String> {
    let (overhang_mm, in_bore_mm, shank_d) = seat?;
    let warnings = camcraft_app::tool_assembly::seat_warnings(overhang_mm, in_bore_mm, shank_d);
    (!warnings.is_empty()).then(|| format!("Warning: {}", warnings.join("; ")))
}

/// The resolver's values for the shown stack, read-only.
/// It posts each reason and says which kinds it posted: (refused, warned).
fn values_row(ui: &mut Ui, state: &mut State, values: Option<&Result<StackValues, String>>, applied: bool) -> (bool, bool) {
    let mut kinds = (false, false);
    match values {
        None => {}
        Some(Ok(v)) => {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{GAUGE}: {:.3} mm", v.gauge_len));
                if let Some(l) = v.lathe {
                    ui.label(format!("{INSCRIBED}: {:.3} mm", v.diameter));
                    ui.label(format!("{NOSE}: {:.3} mm", l.nose_radius));
                    ui.label(format!("{ORIENTATION}: {}", l.orientation.map_or_else(|| "-".to_owned(), |q| q.to_string())));
                    if let Some(text) = overhang_text(l.overhang) {
                        ui.label(text);
                    }
                    if let Some(warn) = overhang_warning_text(l.overhang_seat) {
                        state.post_tool_reason(false, "stack-warning", warn);
                        kinds.1 = true;
                    }
                } else {
                    ui.label(format!("{DIAMETER}: {:.3} mm", v.diameter));
                    ui.label(format!("{CORNER}: {:.3} mm", v.corner_r));
                }
                if !applied {
                    ui.weak("(from the stack edits; not applied)");
                }
            });
        }
        Some(Err(e)) => {
            state.post_tool_reason(true, "stack", format!("The stack does not resolve: {e}"));
            kinds.0 = true;
        }
    }
    kinds
}
