//! #6120: visible "New indexable mill…" modal in the Tool Library window.
//! Picks a cutter body, picks a shared insert (with optional per-seat
//! overrides), sets the seat count, shows live derived cutter facts or
//! named refusals, and creates a normal tool in the document in one undo step.

use egui::{ComboBox, DragValue, Id, RichText, ScrollArea, Ui};

use camcraft_app::component_fit::check_insert_fit;
use camcraft_app::component_library::LibraryComponent;
use camcraft_app::indexable_catalog::decode_insert;
use camcraft_app::milling_cutter::MAX_SEATS;

use crate::state::{IndexableMillDraft, State, first_compatible_insert, suggested_name};

/// Button label in the Tool Library header.
pub(crate) const OPEN: &str = "New indexable mill…";
/// Modal title.
pub(crate) const TITLE: &str = "New indexable mill";
/// Primary action button label.
pub(crate) const CREATE: &str = "Create indexable mill";
/// Cancel button label.
pub(crate) const CANCEL: &str = "Cancel";

/// Draw the "New indexable mill…" modal when open on `state.tool_library`.
pub(super) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(mut draft) = state
        .tool_library
        .as_mut()
        .and_then(|v| v.indexable_mill.take())
    else {
        return;
    };
    let lib = state.component_library();
    let bodies: Vec<&LibraryComponent> = lib.all.iter().filter(|c| c.milling.is_some()).collect();
    let inserts: Vec<&LibraryComponent> = lib
        .all
        .iter()
        .filter(|c| c.component.insert().is_some())
        .collect();

    let mut close = false;
    let mut create = false;
    let width = (ctx.viewport_rect().width() - 32.0).clamp(320.0, 620.0);
    let max_h = (ctx.viewport_rect().height() - 160.0).max(200.0);

    let response = super::super::window_chrome::modal(ctx, Id::unique("new-indexable-mill")).show(ctx, |ui| {
        ui.set_width(width);
        ui.heading(TITLE);
        ui.weak("Pick a cutter body, assign an insert, and set the seat count. Incomplete or incompatible seats are refused by name.");
        if let Some(err) = &lib.error {
            super::super::error_text::error_text(ui, ui.visuals().error_fg_color, err);
        }
        ui.separator();

        let preview = ScrollArea::vertical().id_salt("new_indexable_mill_body").max_height(max_h).show(ui, |ui| {
            // 1. Tool name
            ui.horizontal(|ui| {
                ui.label("Tool name:");
                ui.text_edit_singleline(&mut draft.name);
            });
            ui.add_space(4.0);

            // 2. Cutter body picker
            let prev_body = draft.body_id.clone();
            let body_label = bodies
                .iter()
                .find(|b| b.component.id() == draft.body_id)
                .map_or("Choose a cutter body…", |b| b.component.name());
            ui.horizontal(|ui| {
                ui.label("Cutter body:");
                ComboBox::from_id_salt("indexable_body_combo").selected_text(body_label).width(340.0).show_ui(ui, |ui| {
                    for b in &bodies {
                        ui.selectable_value(&mut draft.body_id, b.component.id().to_owned(), b.component.name());
                    }
                });
            });

            // When the body changes, reset seat count, overrides, and pick first compatible insert.
            if draft.body_id != prev_body
                && let Some(b) = bodies.iter().find(|b| b.component.id() == draft.body_id)
            {
                let first_ins = first_compatible_insert(b, &lib.all);
                draft.group_insert_id = first_ins.map(|i| i.component.id().to_owned());
                draft.seat_count = b
                    .milling
                    .and_then(|m| m.seat_count)
                    .unwrap_or_else(|| u32::try_from(b.component.ports().len().max(1)).unwrap_or(1));
                draft.overrides.clear();
                draft.name = suggested_name(&state.world, b, first_ins);
                draft.error = None;
            }

            let selected_body = bodies.iter().find(|b| b.component.id() == draft.body_id).copied();

            // 3. Seat count
            ui.horizontal(|ui| {
                ui.label("Seat count:");
                let max_seats = u32::try_from(MAX_SEATS).unwrap_or(32);
                ui.add(DragValue::new(&mut draft.seat_count).range(1..=max_seats));
                ui.weak("(effective teeth = occupied seats × engaged edges)");
            });
            ui.add_space(4.0);

            // 4. Shared group insert picker
            let group_label = match draft.group_insert_id.as_deref() {
                None => "None (unassigned)".to_owned(),
                Some(id) => inserts
                    .iter()
                    .find(|i| i.component.id() == id)
                    .map_or_else(|| id.to_owned(), |i| insert_option_label(i, selected_body)),
            };
            ui.horizontal(|ui| {
                ui.label("Insert (all seats):");
                ComboBox::from_id_salt("indexable_insert_combo").selected_text(&group_label).width(360.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut draft.group_insert_id, None, "None (unassigned)");
                    for ins in ordered_inserts(&inserts, selected_body) {
                        let label = insert_option_label(ins, selected_body);
                        ui.selectable_value(&mut draft.group_insert_id, Some(ins.component.id().to_owned()), label);
                    }
                });
            });

            // Show decoded ISO 1832 geometry for the chosen insert.
            if let Some(ins) = draft.group_insert_id.as_deref().and_then(|id| inserts.iter().find(|i| i.component.id() == id))
                && let Some(spec) = ins.component.insert()
            {
                let d = decode_insert(spec);
                let ic = d.inscribed_circle_mm.map_or_else(|| "-".into(), |v| format!("{v:.2} mm"));
                let clr = d.clearance_deg.map_or_else(|| "special".into(), |v| format!("{v:.0}°"));
                let grade = ins.running.as_ref().and_then(|r| r.insert_grade.as_deref()).unwrap_or("-");
                ui.weak(format!(
                    "ISO {}: shape {}, IC {ic}, corner R {:.2} mm, edge {:.0} mm, clearance {clr}, grade: {grade}",
                    d.code,
                    d.shape.letter(),
                    d.corner_radius_mm,
                    d.edge_length_mm
                ));
            }

            // 5. Optional per-seat overrides
            if let Some(body) = selected_body {
                ui.add_space(4.0);
                ui.checkbox(&mut draft.show_overrides, "Per-seat insert overrides");
                if draft.show_overrides {
                    let labels = IndexableMillDraft::seat_labels(body, draft.seat_count);
                    draft.overrides.retain(|(p, _)| labels.iter().any(|l| l == p));
                    for seat_label in labels {
                        seat_override_row(ui, &seat_label, &mut draft, &inserts, selected_body);
                    }
                }
            }

            ui.add_space(6.0);
            ui.separator();

            // 6. Live derived facts or named refusal
            let res = draft.preview(&lib.all);
            match &res {
                Ok((cutter, grade)) => {
                    let facts = cutter.facts(grade.clone());
                    ui.label(RichText::new("Derived cutter").strong());
                    ui.label(format!(
                        "Kind: {}  ·  Effective teeth: {} ({} seats × {} engaged)",
                        cutter.kind,
                        facts.effective_teeth(),
                        facts.occupied_seats,
                        facts.engaged_edges_per_insert
                    ));
                    ui.label(format!(
                        "Nominal Ø (DC): {:.2} mm  ·  Max Ø: {:.2} mm  ·  Cutting basis: {}",
                        facts.nominal_diameter,
                        facts.max_diameter,
                        facts.diameter_basis.label()
                    ));
                    let lead = match (facts.lead_angle_deg, facts.chip_thinning_factor()) {
                        (Some(k), Some(f)) => format!("{k:.1}° (chip thinning ×{f:.2})"),
                        _ => "round insert (variable)".into(),
                    };
                    let ramp = facts.max_ramp_angle_deg.map_or_else(|| "unlimited".into(), |r| format!("{r:.1}°"));
                    ui.label(format!(
                        "Corner R: {:.2} mm  ·  Lead angle: {lead}  ·  APMX: {:.2} mm",
                        cutter.corner_r, facts.apmx
                    ));
                    ui.label(format!(
                        "Center cutting: {}  ·  Max ramp angle: {ramp}",
                        if cutter.center_cutting { "yes" } else { "no (plunge refused)" }
                    ));
                    ui.weak(format!(
                        "Body material: {}  ·  Insert grade: {}",
                        facts.body_material.as_deref().unwrap_or("-"),
                        facts.insert_grade.as_deref().unwrap_or("-")
                    ));
                }
                Err(why) => {
                    super::super::error_text::error_text(ui, ui.visuals().error_fg_color, why);
                }
            }
            if let Some(err) = &draft.error {
                super::super::error_text::error_text(ui, ui.visuals().error_fg_color, err);
            }
            res.is_ok()
        }).inner;

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(CANCEL).clicked() {
                close = true;
            }
            let can_create = preview && !draft.name.trim().is_empty();
            if ui.add_enabled(can_create, egui::Button::new(CREATE)).clicked() {
                create = true;
            }
        });
    });

    if response.should_close() || close {
        return;
    }
    if let Some(view) = state.tool_library.as_mut() {
        view.indexable_mill = Some(draft);
    }
    if create
        && let Err(e) = state.commit_indexable_mill()
        && let Some(d) = state
            .tool_library
            .as_mut()
            .and_then(|v| v.indexable_mill.as_mut())
    {
        d.error = Some(e);
    }
}

fn ordered_inserts<'a>(
    inserts: &[&'a LibraryComponent],
    body: Option<&LibraryComponent>,
) -> Vec<&'a LibraryComponent> {
    let mut compat = Vec::new();
    let mut other = Vec::new();
    let port = body.and_then(|b| b.component.ports().first().copied());
    for &ins in inserts {
        let fits = body
            .zip(port)
            .is_some_and(|(b, p)| check_insert_fit(&b.component, p, &ins.component).is_ok());
        if fits {
            compat.push(ins);
        } else {
            other.push(ins);
        }
    }
    compat.extend(other);
    compat
}

fn insert_option_label(ins: &LibraryComponent, body: Option<&LibraryComponent>) -> String {
    let fits = body
        .and_then(|b| b.component.ports().first().copied().map(|p| (b, p)))
        .is_some_and(|(b, p)| check_insert_fit(&b.component, p, &ins.component).is_ok());
    if fits {
        ins.component.name().to_owned()
    } else {
        format!("{} [incompatible]", ins.component.name())
    }
}

fn seat_override_row(
    ui: &mut Ui,
    seat_label: &str,
    draft: &mut IndexableMillDraft,
    inserts: &[&LibraryComponent],
    body: Option<&LibraryComponent>,
) {
    let existing = draft
        .overrides
        .iter()
        .find(|(p, _)| p == seat_label)
        .map(|(_, ov)| ov.clone());
    let mut choice: Option<Option<String>> = existing; // None = inherit group, Some(None) = unassigned, Some(Some(id)) = override
    let current_text = match &choice {
        None => "Use group insert".to_owned(),
        Some(None) => "Unassigned (incomplete)".to_owned(),
        Some(Some(id)) => inserts
            .iter()
            .find(|i| i.component.id() == id)
            .map_or_else(|| id.clone(), |i| insert_option_label(i, body)),
    };
    ui.horizontal(|ui| {
        ui.label(format!("  {seat_label}:"));
        ComboBox::from_id_salt(("seat_override", seat_label))
            .selected_text(&current_text)
            .width(320.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, None, "Use group insert");
                ui.selectable_value(&mut choice, Some(None), "Unassigned (incomplete)");
                for ins in ordered_inserts(inserts, body) {
                    ui.selectable_value(
                        &mut choice,
                        Some(Some(ins.component.id().to_owned())),
                        insert_option_label(ins, body),
                    );
                }
            });
    });
    match choice {
        None => draft.overrides.retain(|(p, _)| p != seat_label),
        Some(val) => {
            if let Some((_, slot)) = draft.overrides.iter_mut().find(|(p, _)| p == seat_label) {
                *slot = val;
            } else {
                draft.overrides.push((seat_label.to_owned(), val));
            }
        }
    }
}
