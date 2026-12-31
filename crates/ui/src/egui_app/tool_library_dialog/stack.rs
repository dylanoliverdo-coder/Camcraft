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

use egui::Ui;
use solidcraft_ui_kit::{Button, Column, Text, table_custom};

use camcraft_app::model;
use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;
use camcraft_app::tool_body::LATHE_HELD;

#[cfg(test)]
pub(crate) use crate::state::candidates;
use crate::egui_app::fields::numeric::{Field, add};
use crate::egui_app::kit_table::{Face, button_width, cell_width, revealed};
use crate::egui_app::layout::{kit_button, kit_menu};
use crate::state::{ComponentAction, StackDraft, StackValues, State, SwapOffer};

pub(crate) const HEADING: &str = "Component stack";
pub(crate) const ADD: &str = "Add component";
pub(crate) const REMOVE: &str = "Remove last component";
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

/// Draw the stack.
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
        let ctx = RowCtx { derived: &derived, lathe, applied, swaps: &view.swaps };
        table_rows(ui, &mut draft.links, &ctx, &mut edit, &mut swap);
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
        let shown = if offer.is_empty() { "nothing fits" } else { "choose a part" };
        kit_menu(ui, "tool_library_stack_add", shown, 160.0, |ui| {
            for (i, (text, _)) in offer.iter().enumerate() {
                if ui.selectable_label(false, text).clicked() {
                    add = Some(i);
                }
            }
        })
        .labelled_by(label.id)
        .on_hover_text("the document's components that fit; add parts to the document on the My library page");
        if kit_button(ui, !draft.links.is_empty(), false, REMOVE).clicked() {
            draft.links.pop();
        }
    });
    if let Some((_, link)) = add.and_then(|i| offer.get(i)) {
        draft.links.push(link.clone());
    }
    let mut ask = swap.map(|links| ComponentAction::SetStack { tool: name.clone(), links: Some(links) });
    ui.horizontal_wrapped(|ui| {
        if kit_button(ui, stored.is_some(), false, DETACH)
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

/// The words drawn on a row's two buttons; the AccessKit name is longer.
const EDIT_SHOWN: &str = "Edit";
const SWAP_SHOWN: &str = "Swap…";

/// A kit small button that draws `shown` and is named `name` for AccessKit
/// and for the hover (a stack row has several, so the name needs the part).
fn named_button(ui: &mut Ui, shown: &str, name: &str) -> egui::Response {
    let r = solidcraft_ui_kit::button(ui, shown, Button::Small);
    r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name.to_owned()));
    r
}

/// What the rows of the stack table read besides the links.
struct RowCtx<'a> {
    derived: &'a crate::state::ComponentDerived,
    lathe: bool,
    applied: bool,
    swaps: &'a [Vec<SwapOffer>],
}

/// A head of the kit table, in the kit's heading face. Its id names the
/// number fields of its column (AccessKit).
fn head(ui: &mut Ui, label: &str) -> egui::Id {
    let t = solidcraft_theme::Tokens::get();
    let text = egui::RichText::new(label).font(solidcraft_ui_kit::type_face::semibold(t.font_small)).color(t.form_dim);
    ui.add(egui::Label::new(text).truncate()).id
}

/// The stack as the kit table (#6302): one row for each link. A number
/// cell keeps the seam's commit policy (#5038) and is named by its head
/// and its component. `edit` gets the component to edit; `swap` the whole
/// new stack of a pick.
fn table_rows(ui: &mut Ui, links: &mut [AssemblyLink], c: &RowCtx<'_>, edit: &mut Option<String>, swap: &mut Option<Vec<AssemblyLink>>) {
    let ports: Vec<String> = links.iter().map(|l| l.mount.as_ref().and_then(|m| m.port.clone()).unwrap_or_else(|| "-".to_owned())).collect();
    let status: Vec<&str> = links
        .iter()
        .map(|l| c.derived.rows.iter().find(|(r, _, _)| r.component.id() == l.component).map_or("-", |(_, s, _)| super::components::status_text(s)))
        .collect();
    let width = |texts: &mut dyn Iterator<Item = &str>| cell_width(ui, texts, Face::Cell);
    let columns = [
        Column::new(HEADS[0], 0.0).min_content_width(width(&mut [HEADS[0], "99"].into_iter())),
        Column::new(HEADS[1], 1.0).flex().min_content_width(90.0),
        Column::new(HEADS[2], 0.0).min_content_width(width(&mut ports.iter().map(String::as_str).chain([HEADS[2], "spindle"]))),
        Column::new(HEADS[3], 0.0).min_content_width(64.0),
        Column::new(HEADS[4], 0.0).min_content_width(72.0),
        Column::new(HEADS[5], 0.0).min_content_width(width(&mut status.iter().copied().chain([HEADS[5]]))),
        // Edit and Swap are drawn short; their AccessKit names stay whole.
        Column::new("", 0.0).icon_only().min_content_width(button_width(ui, EDIT_SHOWN) + button_width(ui, SWAP_SHOWN) + 8.0),
    ];
    let mut ids = [egui::Id::NULL; 6];
    let cell = |ui: &mut Ui, v: &str| solidcraft_ui_kit::text(ui, v, Text::Cell);
    table_custom(ui, "tool_library_stack", &columns, "", |ui, table| {
        // The kit's compact row: the stack group stays on the screen.
        table.compact();
        table.headers(ui, |ui, i| match (HEADS.get(i), ids.get_mut(i)) {
            (Some(h), Some(slot)) => {
                *slot = head(ui, h);
                true
            }
            _ => false,
        });
        for (i, link) in links.iter_mut().enumerate() {
            let row = c.derived.rows.iter().find(|(r, _, _)| r.component.id() == link.component);
            let key = format!("{i}:{}", link.component);
            let mut reveal = false;
            let shown = table.row(ui, &key, false, |cells| {
                cells.cell(|ui| cell(ui, &i.saturating_add(1).to_string()));
                let component = cells.cell(|ui| {
                    cell(ui, &row.map_or_else(|| format!("{} (not in the document)", link.component), |(r, _, _)| r.component.name().to_owned()))
                });
                match link.mount.as_mut() {
                    Some(m) => {
                        cells.cell(|ui| cell(ui, &m.port.clone().unwrap_or_else(|| "-".to_owned())));
                        // #5038: the seam's commit policy - focus without typing writes nothing.
                        cells.cell(|ui| {
                            add(ui, &mut m.z_rot_deg, -360.0..=360.0, Field::new(1.0)).labelled_by(ids[3]).labelled_by(component.id);
                        });
                        cells.cell(|ui| {
                            let mut p = m.projection_mm.unwrap_or(0.0);
                            add(ui, &mut p, 0.0..=1000.0, Field::new(0.5))
                                .labelled_by(ids[4])
                                .labelled_by(component.id)
                                .on_hover_text(if c.lathe { LATHE_OVERHANG_HOVER } else { STICKOUT_HOVER });
                            m.projection_mm = (p > 0.0).then_some(p);
                        });
                    }
                    None => {
                        cells.cell(|ui| cell(ui, "spindle"));
                        cells.cell(|ui| cell(ui, "-"));
                        cells.cell(|ui| cell(ui, "-"));
                    }
                }
                cells.cell(|ui| cell(ui, row.map_or("-", |(_, s, _)| super::components::status_text(s))));
                cells.cell(|ui| {
                    let Some((r, _, users)) = row else { return };
                    let edit_button = |ui: &mut Ui| named_button(ui, EDIT_SHOWN, &format!("Edit {}", r.component.name()));
                    let shown = revealed(ui, &mut reveal, edit_button);
                    if shown
                        .on_hover_text(format!("edit this shared component: {} tool(s) use it", users.len()))
                        .clicked()
                    {
                        *edit = Some(link.component.clone());
                    }
                    swap_menu(ui, r.component.name(), c.applied, c.swaps.get(i).map_or(&[][..], Vec::as_slice), swap, &mut reveal);
                });
            });
            // The table's own scroll takes a button's scroll request: the row
            // asks the editor's scroll for itself.
            if reveal || shown.gained_focus() {
                table.reveal_row(shown.rect);
            }
        }
    });
}

/// Row `name`'s swap menu on SolidCraft's kit menu (#5959): the
/// replacements with which the stack still resolves; a pick sets `swap` to
/// the whole new stack.
fn swap_menu(ui: &mut Ui, name: &str, applied: bool, offers: &[SwapOffer], swap: &mut Option<Vec<AssemblyLink>>, reveal: &mut bool) {
    let enabled = applied && !offers.is_empty();
    let r = ui
        .add_enabled_ui(enabled, |ui| {
            revealed(ui, reveal, |ui| named_button(ui, SWAP_SHOWN, &swap_label(name)))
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
