//! Tab sections (`Settings` and `Operations`) for the desktop Post dialog (#258).
//!
//! Provenance: our own design split from `post_dialog` at the 400-line law.

use camcraft_app::schema::{BetweenSetups, EndUnits, ThreadingOutput};
use camcraft_app::{model, operation, posting, setup, setup_post_options};
use egui::{ComboBox, RichText, Role, TextEdit, Ui, WidgetInfo};

use super::colorvision::text_inks;
use super::kit_rows::{self, Row, Section, Spec};
use super::fields;
use super::layout::{check_row, group, prop_row, prop_row_hint};
use super::post_dialog::PostDialogState;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// The header's scope. One file per setup names every file in this post
/// (#7053). Any other choice keeps the active setup's line (#2292).
pub(super) fn scope_line(state: &State, dlg: &PostDialogState, post_label: &str) -> String {
    if dlg.options.between_setups == BetweenSetups::FilePerSetup
        && let Some(active) = dlg.setup_target.as_deref()
        && let Some(line) = setup_post_options::file_per_setup_scope(
            active,
            post_label,
            &setup_post_options::export_setups(&state.world),
        )
    {
        return line;
    }
    match &dlg.setup_target {
        Some(s) => format!("Setup: {s} ({post_label})"),
        None => post_label.to_string(),
    }
}

pub(super) fn draw_output_section(ui: &mut Ui, dlg: &mut PostDialogState) {
    group(ui, "Output target", None, |ui| {
        prop_row(ui, "Output folder", |ui| {
            if ui.button("Browse…").clicked()
                && let Some(dir) = crate::file_dialog::FileDialog::new()
                    .set_title("Choose NC output folder")
                    .pick_folder()
            {
                dlg.target_dir = dir.display().to_string();
            }
            fields::named(
                ui.add(
                    TextEdit::singleline(&mut dlg.target_dir)
                        .desired_width(210.0)
                        .hint_text("ask on Post…"),
                ),
                "Output folder",
            );
        });
        let agie = posting::agie::is_native(&dlg.post);
        if agie {
            ui.label("A new job folder will contain the AgieVision job files (ISO, SBR, SBL).");
            ui.label("AGIE_QN2 · Cold die steel 0001 · Berco Cut 0.25 mm · Requested finish: Fine Ra 0.30 µm");
            ui.label("Check the effective work quality on the AgieVision control before assigning cutting steps.");
            ui.label("The AgieVision control applies wire compensation and selects trim passes. Predrill the 2 mm start hole.");
        }
        let name_label = if agie {
            "Job folder name"
        } else if dlg.options.per_op {
            "Program prefix"
        } else {
            "Program file"
        };
        prop_row(ui, name_label, |ui| {
            fields::named(
                ui.add(TextEdit::singleline(&mut dlg.file_name).desired_width(210.0)),
                name_label,
            );
        });
    });
}

const NAME_HINT: &str = "What the post writes after BEGIN PGM and END PGM: the program number, or CAMCRAFT when blank. Not the file name and not the comment. With one file per operation: the first program; later ones count up";
const COMMENT_HINT: &str = "A header comment. The Heidenhain ISO and SINUMERIK posts also use it as the program name; Heidenhain Klartext does not";

/// #7014: the `BEGIN PGM` name of the Klartext post for the typed number; `None` for another post or a
/// number the rules refuse (the Apply button refuses it by name).
fn klartext_name_text(dlg: &PostDialogState) -> Option<String> {
    let info = camcraft_app::schema::ProgramInfo { number: posting::parse_program_number(&dlg.program_number).ok()?, comment: None };
    posting::posted_program_name(&dlg.post, &info, 1).ok().flatten()
}

pub(super) fn draw_program_section(ui: &mut Ui, dlg: &mut PostDialogState) {
    group(ui, "Program", None, |ui| {
        prop_row_hint(ui, "Program number", "O0001 when blank (1 to 9999)", |ui| {
            fields::named(
                ui.add(
                    TextEdit::singleline(&mut dlg.program_number)
                        .desired_width(90.0)
                        .hint_text("1"),
                ),
                "Program number",
            );
        });
        if let Some(name) = klartext_name_text(dlg) {
            prop_row_hint(ui, "Program name on control", NAME_HINT, |ui| {
                fields::named(ui.label(RichText::new(name).monospace()), "Program name on control");
            });
        }
        prop_row_hint(
            ui,
            "Program comment",
            COMMENT_HINT,
            |ui| {
                fields::named(
                    ui.add(
                        TextEdit::singleline(&mut dlg.program_comment)
                            .desired_width(210.0)
                            .hint_text("machine name"),
                    ),
                    "Program comment",
                );
            },
        );
        prop_row(ui, "Output", |ui| {
            let text = if dlg.options.per_op {
                "One file per operation"
            } else {
                "One program"
            };
            let cb = ComboBox::from_id_salt("post_dlg_output")
                .selected_text(text)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut dlg.options.per_op, false, "One program");
                    ui.selectable_value(
                        &mut dlg.options.per_op,
                        true,
                        "One file per operation",
                    );
                });
            fields::named(cb.response, "Output");
        });
        prop_row(ui, "Between setups", |ui| {
            let cb = ComboBox::from_id_salt("post_dlg_between")
                .selected_text(dlg.options.between_setups.label())
                .show_ui(ui, |ui| {
                    for b in BetweenSetups::ALL {
                        ui.selectable_value(&mut dlg.options.between_setups, b, b.label());
                    }
                });
            fields::named(cb.response, "Between setups");
        });
        if let Some((inch_word, mm_word)) = &dlg.end_units_words {
            prop_row(ui, "End units", |ui| {
                let inch_label = format!("Inch ({inch_word})");
                let mm_label = format!("mm ({mm_word})");
                let eu_label = |u: EndUnits| match u {
                    EndUnits::Leave => "Leave modal",
                    EndUnits::Inch => inch_label.as_str(),
                    EndUnits::Millimeters => mm_label.as_str(),
                };
                let cb = ComboBox::from_id_salt("post_dlg_end_units")
                    .selected_text(eu_label(dlg.options.end_units))
                    .show_ui(ui, |ui| {
                        for u in [EndUnits::Leave, EndUnits::Inch, EndUnits::Millimeters] {
                            ui.selectable_value(&mut dlg.options.end_units, u, eu_label(u));
                        }
                    });
                fields::named(cb.response, "End units");
            });
        } else if let Some(asked) = match dlg.options.end_units {
            EndUnits::Inch => Some("Inch"),
            EndUnits::Millimeters => Some("mm"),
            EndUnits::Leave => None,
        } {
            prop_row(ui, "End units", |ui| {
                ui.label(format!("{asked} (not supported by this post)"));
                if ui.button("Clear to Leave modal").clicked() {
                    dlg.options.end_units = EndUnits::Leave;
                }
            });
        }
        if let Some(pass) = super::post_options::pass_word(&dlg.post) {
            prop_row(ui, "Threading", |ui| {
                let passes = format!("{pass} passes");
                let th_label = |t: ThreadingOutput| match t {
                    ThreadingOutput::G32Passes => passes.as_str(),
                    ThreadingOutput::G76Cycle => "G76 cycle",
                };
                let cb = ComboBox::from_id_salt("post_dlg_threading")
                    .selected_text(th_label(dlg.options.threading))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut dlg.options.threading,
                            ThreadingOutput::G32Passes,
                            th_label(ThreadingOutput::G32Passes),
                        );
                        ui.selectable_value(
                            &mut dlg.options.threading,
                            ThreadingOutput::G76Cycle,
                            th_label(ThreadingOutput::G76Cycle),
                        );
                    });
                fields::named(cb.response, "Threading");
            });
        }

        labeled_check(ui, "Skip pauses and homes", &mut dlg.options.skip_stops);
        labeled_check(ui, "Smoothing", &mut dlg.options.smoothing);
        labeled_check(ui, "Explain G-code", &mut dlg.options.explain);
    });
}

fn labeled_check(ui: &mut Ui, label: &str, v: &mut bool) {
    let r = check_row(ui, label, v);
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *v, label));
}

pub(super) fn draw_operations_tab(ui: &mut Ui, state: &State) {
    let inks = text_inks(ui, &state.session_prefs);
    ui.label(
        RichText::new(format!(
            "Post: {}",
            posting::post_ref_label(&posting::post_of(&state.world))
        ))
        .strong(),
    );
    let problems = setup_post_options::program_problems(&state.world);
    for p in &problems {
        ui.colored_label(inks.error, p);
    }
    ui.separator();
    // #5960: the kit rows. A row is read-only: a click, Enter or Space
    // on it picks nothing (the kit row is a button and a Tab stop).
    let spec = Spec { id: "post_dlg_ops", heads: &OPS_HEADS, selected: None, hint: "", empty: NO_OPS };
    let _ = kit_rows::rows(ui, &spec, &[Section::plain(op_rows(state))]);
}

/// The heads of the Operations tab's table; the operation's name heads
/// each row, as it names the row.
pub(super) const OPS_HEADS: [&str; 4] = ["Operation", "Setup", "Kind", "Status"];
/// What the Operations tab says when the program has no operation.
pub(super) const NO_OPS: &str = "No operations in the program.";

/// One row for each operation, in program order.
fn op_rows(state: &State) -> Vec<Row> {
    setup::operation_order(&state.world)
        .into_iter()
        .filter_map(|(name, e)| {
            let op = model::operation_of(&state.world, &e)?;
            let setup_name = setup::effective(&state.world, op.setup.as_deref()).unwrap_or_else(|| "Default".to_owned());
            let status = op_status_label(state, &e, op.suppressed);
            Some(Row { id: name.clone(), cells: vec![name, setup_name, op.params.kind().to_string(), status.to_owned()] })
        })
        .collect()
}

/// The Status cell: a suppressed operation says so whatever its path.
pub(super) fn status_word(suppressed: bool, status: operation::OpStatus) -> &'static str {
    if suppressed {
        return "Suppressed";
    }
    match status {
        operation::OpStatus::Ok => "Ready",
        operation::OpStatus::Stale => "Stale",
        operation::OpStatus::Never => "Ungenerated",
        operation::OpStatus::Failed => "Failed",
    }
}

/// The Status column of one operation (#6123): the word of the shared
/// `OperationState` (the per-change hold cache, one truth with the Browser
/// and the op page). A path the post refuses reads "Post refused" and a
/// blocked operation (a machine that cannot run it, a tool problem)
/// reads "Blocked", and a path that skipped stretches reads "Incomplete",
/// never "Ready".
pub(super) fn op_status_label(state: &State, e: &flecs_ecs::prelude::Entity, suppressed: bool) -> &'static str {
    if suppressed {
        return "Suppressed";
    }
    match OperationState::read(state, e).word {
        Word::PostRefused => "Post refused",
        Word::Blocked => "Blocked",
        Word::Incomplete => "Incomplete",
        _ => status_word(false, operation::status_of(&state.world, e)),
    }
}
