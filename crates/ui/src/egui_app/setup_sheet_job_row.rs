//! The Setups page's "Sheet job" checklist (#3070): the answers a flat-sheet
//! router job needs, in one group - sheet size and thickness, where Z zero
//! is (sheet top or spoilboard), the through-cut allowance into the
//! spoilboard (always shown), XY zero (front left by default) and the clamp
//! clearance. Apply queues `CommandKind::SetSheetJob`, which lands ONE
//! undoable `SetSheetJob` (stock, WCS and the record); Clear drops the
//! record. Nothing here writes the world. Shown on a milling setup whose
//! machine offers it (#2410: a router, or no machine), and on any setup
//! that already states a job.
//! Provenance: our own page law (issue #3070); no vendor material consulted.

use egui::{RichText, Ui};

use super::layout::kit_choice;

use camcraft_app::machine::Kind;
use camcraft_app::sheet_job::{self, SheetCorner, SheetJob, SheetZero, MAX_ALLOWANCE, MAX_CLAMP_CLEARANCE};
use camcraft_app::router_offer::{self, RouterOption};
use camcraft_app::{model, setup_mount};

use crate::state::{CommandKind, State};

/// The least width of this page's dropdowns; one grows to fit its text (#6302).
const PICK_W: f32 = 190.0;

/// The group title, pinned by the structural twin.
pub(crate) const GROUP: &str = "Sheet job";
/// The Apply and Clear words, pinned by the structural twin.
pub(crate) const APPLY: &str = "Apply sheet job";
pub(crate) const CLEAR: &str = "Clear sheet job";
/// The allowance row's words: the one answer never left implicit.
pub(crate) const ALLOWANCE_LABEL: &str = "    Through-cut allowance into spoilboard";
/// The allowance a fresh checklist offers, mm (shown, never hidden).
const DEFAULT_ALLOWANCE: f64 = 0.3;

/// Whether the group is drawn for `name`: a milling setup whose machine
/// offers the sheet job (a router, or no machine - #2410), or one that
/// already states a job (a stated job is never hidden).
pub(super) fn shown(state: &State, name: &str) -> bool {
    let offered = matches!(setup_mount::kind_of_setup(&state.world, Some(name)), Kind::Mill)
        && router_offer::offers(&state.world, Some(name), RouterOption::SheetJob);
    offered || sheet_job::of(&state.world, name).is_some()
}

/// The checklist a fresh group offers: the stated job, else the setup's
/// stock box as the sheet, Z zero on top, XY zero front left.
fn first_draft(state: &State, name: &str) -> SheetJob {
    if let Some(j) = sheet_job::of(&state.world, name) {
        return j;
    }
    let (length, width, thickness) = model::stock_world_aabb_for(&state.world, Some(name)).map_or((600.0, 400.0, 18.0), |b| {
        (b.max.x - b.min.x, b.max.y - b.min.y, b.max.z - b.min.z)
    });
    SheetJob {
        length,
        width,
        thickness,
        z_zero: SheetZero::Top,
        xy_zero: SheetCorner::FrontLeft,
        allowance: DEFAULT_ALLOWANCE,
        clamp_clearance: 0.0,
    }
}

fn mm_row(ui: &mut Ui, label: &str, v: &mut f64, max: f64) {
    ui.horizontal(|ui| {
        // #1119: the row's label is the field's accessible name.
        let lab = ui.label(label);
        // #5038: the seam's commit policy - focus without typing writes nothing.
        let field = super::fields::numeric::Field { suffix: " mm", ..super::fields::numeric::Field::new(0.1) };
        super::fields::numeric::add(ui, v, 0.0..=max, field).labelled_by(lab.id);
    });
}

fn zero_words(z: SheetZero) -> &'static str {
    match z {
        SheetZero::Top => "Sheet top",
        SheetZero::Spoilboard => "Spoilboard",
    }
}

fn corner_words(c: SheetCorner) -> &'static str {
    match c {
        SheetCorner::FrontLeft => "Front left",
        SheetCorner::FrontRight => "Front right",
        SheetCorner::BackLeft => "Back left",
        SheetCorner::BackRight => "Back right",
        SheetCorner::Centre => "Centre",
    }
}

/// What a job means for the program, in one line.
pub(crate) fn summary(j: &SheetJob) -> String {
    let floor = match j.z_zero {
        SheetZero::Top => -(j.thickness + j.allowance),
        SheetZero::Spoilboard => -j.allowance,
    };
    format!(
        "Z0 on the {}; cuts may go {:.2} mm into the spoilboard (deepest Z{floor:.2}); rapids stay {:.2} mm over the sheet",
        zero_words(j.z_zero).to_lowercase(),
        j.allowance,
        j.clamp_clearance
    )
}

/// One setup's checklist.
pub(super) fn row(ui: &mut Ui, state: &mut State, name: &str) {
    let held = sheet_job::of(&state.world, name);
    let id = ui.scope_id().with(("setup_sheet_job_draft", name));
    let mut d: SheetJob = ui.data_mut(|m| *m.get_temp_mut_or_insert_with(id, || first_draft(state, name)));
    let limit = camcraft_app::stock::MAX_STOCK_DIM;
    mm_row(ui, "    Sheet length (X)", &mut d.length, limit);
    mm_row(ui, "    Sheet width (Y)", &mut d.width, limit);
    mm_row(ui, "    Sheet thickness", &mut d.thickness, limit);
    ui.horizontal(|ui| {
        let lab = ui.label("    Z zero");
        let rows: Vec<_> = [SheetZero::Top, SheetZero::Spoilboard].into_iter().map(|z| (z, zero_words(z).to_string(), None)).collect();
        let r = kit_choice(ui, ("sheet_z_zero", name), &mut d.z_zero, &rows, PICK_W);
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
    });
    mm_row(ui, ALLOWANCE_LABEL, &mut d.allowance, MAX_ALLOWANCE);
    ui.horizontal(|ui| {
        let lab = ui.label("    XY zero");
        let corners = [SheetCorner::FrontLeft, SheetCorner::FrontRight, SheetCorner::BackLeft, SheetCorner::BackRight, SheetCorner::Centre];
        let rows: Vec<_> = corners.into_iter().map(|c| (c, corner_words(c).to_string(), None)).collect();
        let r = kit_choice(ui, ("sheet_xy_zero", name), &mut d.xy_zero, &rows, PICK_W);
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
    });
    mm_row(ui, "    Clamp / screw clearance", &mut d.clamp_clearance, MAX_CLAMP_CLEARANCE);
    ui.label(RichText::new(format!("      {}", summary(&d))).small().weak());
    let mut queued: Option<Option<SheetJob>> = None;
    ui.horizontal(|ui| {
        let hover = "Sets this setup's stock to the sheet and moves its WCS to the stated zero, as one undo step. \
                     The post refuses a cut deeper than the allowance into the spoilboard, or a rapid across \
                     below the clamp clearance.";
        if ui.button(APPLY).on_hover_text(hover).clicked() {
            queued = Some(Some(d));
        }
        if held.is_some() && ui.button(CLEAR).clicked() {
            queued = Some(None);
        }
    });
    let words = held.map_or_else(|| "No sheet job stated".to_owned(), |j| format!("Stated: {}", summary(&j)));
    ui.label(RichText::new(format!("      {words}")).weak());
    if let Some(job) = queued {
        state.pending.push_back(CommandKind::SetSheetJob { setup: name.to_owned(), job });
    }
    ui.data_mut(|m| m.insert_temp(id, d));
}

#[cfg(test)]
mod tests {
    use egui::Vec2;
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    use super::*;
    use crate::egui_app::test_harness::Harness;

    fn frame(ui: &mut egui::Ui, st: &mut State) {
        st.drain_actions();
        row(ui, st, "Setup1");
    }

    fn pick(h: &mut Harness<'static, State>, shown: &str, row: &str) {
        h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(shown)).click();
        h.run();
        h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(row)).click();
        h.run();
    }

    /// #6302: Z zero and XY zero write the choice the row names into the
    /// stated job; a row mapped to a different value goes red.
    #[test]
    fn the_z_zero_and_xy_zero_dropdowns_write_the_rows_they_name() {
        let mut state = State::new();
        state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        state.drain_actions();
        let mut h = Harness::builder().with_size(Vec2::new(700.0, 500.0)).build_ui_state(frame, state);
        h.run();
        assert!(sheet_job::of(&h.state().world, "Setup1").is_none(), "drawing states no job");
        pick(&mut h, "Sheet top", "Spoilboard");
        pick(&mut h, "Front left", "Back right");
        h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(APPLY)).click();
        h.run();
        let job = sheet_job::of(&h.state().world, "Setup1").expect("the job is stated");
        assert_eq!(job.z_zero, SheetZero::Spoilboard);
        assert_eq!(job.xy_zero, SheetCorner::BackRight);
        pick(&mut h, "Spoilboard", "Sheet top");
        pick(&mut h, "Back right", "Centre");
        h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(APPLY)).click();
        h.run();
        let job = sheet_job::of(&h.state().world, "Setup1").expect("the job is stated");
        assert_eq!((job.z_zero, job.xy_zero), (SheetZero::Top, SheetCorner::Centre));
    }
}
