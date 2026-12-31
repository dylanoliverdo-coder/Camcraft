//! #2501: the Model page and its placement draft (apply, quarter-turn), moved verbatim out of `pages` at the 400-line law; our own port, specced from imgui setup.rs (our code), no HSMWorks material involved.

use super::*;
use super::super::layout::{group_open, prop_row};

/// Queue the Model page's placement draft as a `MoveModel` (M5.2 G) -
/// the `apply_wcs_drafts` shape, one command kind over.
fn apply_model_draft(state: &mut State) {
    state.pending.push_back(CommandKind::MoveModel {
        name: state.model_ui.name.clone(),
        pos: [state.model_ui.x, state.model_ui.y, state.model_ui.z],
        roll_deg: state.model_ui.roll_deg,
        pitch_deg: state.model_ui.pitch_deg,
        yaw_deg: state.model_ui.yaw_deg,
    });
}

/// Quarter-turn the drafted part about a WORLD axis and write: the
/// `turn_wcs` law (the turn premultiplies the draft's rotation), on
/// the page that owns a full placement editor.
fn turn_model(state: &mut State, axis: usize, sign: f64) {
    // #6884: the draft's angles go through the app's finite-angle law. The
    // builder alone substitutes identity for a non-finite angle, so a NaN
    // draft would be silently replaced by a clean quarter-turn - a draft
    // and a queued `MoveModel` the user never asked for. Refused, the
    // draft keeps its values and nothing is queued.
    let q = match from_euler_degrees([
        state.model_ui.roll_deg,
        state.model_ui.pitch_deg,
        state.model_ui.yaw_deg,
    ]) {
        Ok(q) => q,
        Err(err) => {
            state.refuse(ErrorScope::Setup, format!("part not moved: {err}"));
            return;
        }
    };
    let turn = quat_from_axis_angle(axis, sign * 90.0f64.to_radians());
    let (r, p, y) = quat_to_euler(quat_mul(turn, q));
    state.model_ui.roll_deg = r.to_degrees();
    state.model_ui.pitch_deg = p.to_degrees();
    state.model_ui.yaw_deg = y.to_degrees();
    apply_model_draft(state);
}

// ---------------------------------------------------------------- model page

/// The folds with what a job needs now and then.
pub(crate) const IMPORT_DETAIL: &str = "Import detail";
pub(crate) const MESH_REPAIR: &str = "Mesh repair";

/// Mesh repair (M13.11): weld and fill on the user's say-so, never on import. The
/// button queues `RepairModel`; the report lands in the status line and stays on the
/// page while this model is there.
fn mesh_repair(ui: &mut Ui, state: &mut State, name: &str, u: units::Unit) {
    prop_row(ui, "Weld tolerance", |ui| num(ui, u, &mut state.repair_ui.weld_tol));
    prop_row(ui, "Largest hole to fill (edges)", |ui| {
        // #5038: the seam's commit policy - focus without typing writes nothing.
        let r = super::super::fields::numeric::add(ui, &mut state.repair_ui.max_hole_edges, 3..=100_000, super::super::fields::numeric::Field::new(1.0));
        super::super::layout::name_by_row(ui, r)
    });
    hint(
        ui,
        "Welds vertices closer than the tolerance, drops degenerate facets, then closes every \
         boundary loop up to the stated size by ear clipping in its plane. Non-manifold or \
         non-planar holes are refused by name; undo restores the facets.",
    );
    if ui.button("Repair mesh").clicked() {
        state.pending.push_back(CommandKind::RepairModel {
            name: name.to_owned(),
            weld_tol: state.repair_ui.weld_tol,
            max_hole_edges: state.repair_ui.max_hole_edges,
        });
    }
}

pub(super) fn model_page(ui: &mut Ui, state: &mut State, name: String) {
    let u = state.units();
    ui.heading(format!("Model: {name}"));
    let Some(entity) = model::find_by_name(&state.world, &name) else {
        ui.label("It is gone from the document.");
        return;
    };
    // #864: a model imported coarser than the importer promises says so,
    // with the error it carries and what that does to the checks.
    if let Some(chord) = camcraft_app::model_fidelity::chord_of(&state.world, &entity) {
        ui.label(camcraft_app::mesh_open::summary(&state.world, &entity, chord));
        // #1610: an incomplete model's line already says what to do.
        if camcraft_app::mesh_open::hole_of(&state.world, &entity).is_none() {
            hint(
            ui,
            "This model is approximated more coarsely than usual: it was too large to import at \
             full detail, or the file's own edges lie off their surfaces. Gouge checks against it \
             are stricter to make up for that; when it is too coarse to check at all, its \
             operations are refused at the post. Raise the STEP facet budget (Import detail) and import the \
             file again, or export the file again with a tighter tolerance, to clear this.",
            );
        }
    }
    // #5933: the bounds come from the frame cache, not a walk per frame.
    if let Some(a) = crate::body_extent::world_bounds(state, &entity).filter(|b| b.any) {
        let size = format!(
            "{} x {} x {} {}",
            units::len(a.max[0] - a.min[0], u, 1),
            units::len(a.max[1] - a.min[1], u, 1),
            units::len(a.max[2] - a.min[2], u, 1),
            u.suffix()
        );
        prop_row(ui, "Size", |ui| ui.label(size));
    }
    // #1339: a mesh of unknown fidelity can be vouched for: never behind a fold, as
    // it changes what the checks trust.
    super::super::vouch_row::row(ui, state, &entity, &name);
    // Placement (M5.2 G): the M3.2 flip grew its two missing angles.
    // The draft mirrors the world whenever the page moves to another
    // model; typing edits the draft, Apply (or a turn button) writes
    // through `MoveModel` - the numbers on screen and the geometry in
    // the viewport are the same Location, one write apart.
    if state.model_ui.name != name {
        let loc = model::transform_of(&state.world, &entity).unwrap_or_default();
        let (roll, pitch, yaw) = quat_to_euler(loc.rot);
        state.model_ui = ModelUi {
            name: name.clone(),
            x: loc.pos.x,
            y: loc.pos.y,
            z: loc.pos.z,
            roll_deg: roll.to_degrees(),
            pitch_deg: pitch.to_degrees(),
            yaw_deg: yaw.to_degrees(),
        };
    }
    ui.add_space(6.0);
    prop_row(ui, "X", |ui| num(ui, u, &mut state.model_ui.x));
    prop_row(ui, "Y", |ui| num(ui, u, &mut state.model_ui.y));
    prop_row(ui, "Z", |ui| num(ui, u, &mut state.model_ui.z));
    prop_row(ui, "Tilt about X (roll)", |ui| num_plain(ui, &mut state.model_ui.roll_deg));
    prop_row(ui, "Tilt about Y (pitch)", |ui| num_plain(ui, &mut state.model_ui.pitch_deg));
    prop_row(ui, "Turn about Z (yaw)", |ui| num_plain(ui, &mut state.model_ui.yaw_deg));
    // One row for each axis: a quarter turn about the world axis each way, at once.
    for (axis, word) in ["X", "Y", "Z"].iter().enumerate() {
        let sign = prop_row(ui, &format!("Quarter turn {word}"), |ui| {
            ui.horizontal(|ui| {
                let mut turn = |label: &str, name: String| super::super::fields::named(super::super::layout::button(ui, label), &name).clicked();
                let (minus, plus) = (turn("-90\u{b0}", format!("Turn {word}-")), turn("+90\u{b0}", format!("Turn {word}+")));
                f64::from(i8::from(plus) - i8::from(minus))
            })
            .inner
        });
        if sign != 0.0 {
            turn_model(state, axis, sign);
        }
    }
    if super::super::layout::kit_primary(ui, true, "Apply").clicked() {
        apply_model_draft(state);
    }
    // #4565: one picked face onto the active setup's Z plane.
    super::super::model_align_row::section(ui, state, &name);
    // Pockets and slots (#511): recognition on a click, Create per row.
    super::super::pockets_page::section(ui, state, &name);
    // Holes (#6131): grouped detection by diameter and type, one click creates all.
    super::super::model_holes_page::section(ui, state, &name);
    // #561: the part into a fixture (or a fixture onto the part) by mates.
    super::super::locate_form::model_row(ui, state, &name);
    group_open(ui, IMPORT_DETAIL, None, false, |ui| {
        let tris = model::facets_of(&state.world, &entity).map_or(0, |f| f.len());
        ui.label(format!("{tris} triangle(s)"));
        super::super::step_budget_row::row(ui, state, &entity);
    });
    group_open(ui, MESH_REPAIR, None, false, |ui| mesh_repair(ui, state, &name, u));
    if let Some((who, line)) = &state.repair_ui.last
        && *who == name
    {
        ui.label(format!("Last repair: {line}"));
    }
    let users: Vec<String> = model::named_entities(&state.world)
        .into_iter()
        .filter(|(_, e)| model::is_operation(&state.world, e))
        .filter_map(|(n, e)| {
            model::operation_of(&state.world, &e).and_then(|op| match &op.src {
                SrcRef::Entity(s) if *s == name => Some(n),
                _ => None,
            })
        })
        .collect();
    if users.is_empty() {
        ui.label("No operation uses it as a source.");
    } else {
        ui.label(format!("Source for: {}", users.join(", ")));
    }
    if model::stock_def_of(&state.world, &entity)
        .is_some_and(|s| matches!(s, StockShape::FromModel { source } if source == name))
    {
        ui.label("It is also the stock solid (the Stock row of the setup, in the Browser).");
    }
    ui.label("Selected now: Del removes it (undo restores).");
}

#[cfg(test)]
#[path = "pages_model_tests.rs"]
mod tests;
