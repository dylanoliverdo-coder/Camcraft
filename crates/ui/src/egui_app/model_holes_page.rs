//! The Model page's "Holes" section (#6131): a Detect holes button, detected
//! hole groups by `(diameter, hole_type)`, per-group Create buttons, and a
//! one-click button that creates one Drill, Tap, or Thread operation for each
//! group in one undo step.
//!
//! Provenance: our own UI over `app::operation::hole_groups`.

use egui::Ui;

use camcraft_app::drilling::HoleGroup;
use camcraft_app::operation::HoleOpKind;
use camcraft_app::units::{self, Unit};

use super::layout::{button, button_enabled, hint, list_row};
use crate::state::State;

/// One group row's description for the Model page.
pub(crate) fn row_text(i: usize, g: &HoleGroup, kind: HoleOpKind, u: Unit) -> String {
    format!(
        "{}  Ø{} {}  {}  {} hole(s)  -> {}",
        i + 1,
        units::len(g.diameter, u, 2),
        u.suffix(),
        g.hole_type.label(),
        g.holes.len(),
        kind.label(),
    )
}

pub(super) fn section(ui: &mut Ui, state: &mut State, model: &str) {
    let u = state.units();
    ui.add_space(6.0);
    list_row(ui, "Holes");
    let rows: Option<Vec<(String, HoleOpKind, Option<String>)>> =
        state.hole_scan_for(model).map(|found| {
            found
                .iter()
                .enumerate()
                .map(|(i, g)| {
                    let kind = state.hole_group_default_kind(g);
                    let tool = state.hole_group_tool(g, kind);
                    (row_text(i, g, kind, u), kind, tool)
                })
                .collect()
        });
    match &rows {
        None => hint(
            ui,
            "Groups axial holes by diameter and type (through, blind, counterbored, tapped).",
        ),
        Some(r) if r.is_empty() => hint(ui, "No axial holes on this model."),
        Some(_) => {}
    }
    let mut create_one: Option<(usize, HoleOpKind)> = None;
    let mut all_ready = rows.as_ref().is_some_and(|r| !r.is_empty());
    for (i, (text, kind, tool)) in rows.iter().flatten().enumerate() {
        all_ready &= tool.is_some();
        ui.horizontal(|ui| {
            list_row(ui, text);
            let label = kind.label();
            let tip = match tool {
                Some(t) => format!("Adds a {label} with {t} for this group (one undo step)"),
                None => format!("Add a fitting {label} tool to the document first"),
            };
            if button_enabled(ui, tool.is_some(), format!("Create {label}"))
                .on_hover_text(tip)
                .clicked()
            {
                create_one = Some((i, *kind));
            }
        });
    }
    let mut create_all = false;
    ui.horizontal(|ui| {
        if button(ui, "Detect holes").clicked() {
            state.detect_model_holes(model);
        }
        if rows.as_ref().is_some_and(|r| !r.is_empty()) {
            let tip = if all_ready {
                String::from("Adds one Drill, Tap, or Thread operation for each group (one undo step)")
            } else {
                String::from("Add a fitting tool for each group to the document first")
            };
            if button_enabled(ui, all_ready, "Create all hole operations")
                .on_hover_text(tip)
                .clicked()
            {
                create_all = true;
            }
        }
    });
    if let Some((i, kind)) = create_one {
        state.create_from_hole_group(model, i, kind);
    } else if create_all {
        state.create_all_hole_groups(model);
    }
}
