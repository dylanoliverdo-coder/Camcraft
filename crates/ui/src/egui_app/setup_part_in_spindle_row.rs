//! Part-in-spindle mode and table stations on the Setups page (#4487):
//! shown on a mill setup (or any setup that already states the mode).
//! Each edit queues `CommandKind::SetPartInSpindle` or
//! `CommandKind::SetTableStation`, which lands as one undoable command.
//! Provenance: our own page law over `camcraft_app::part_in_spindle`;
//! no vendor material consulted.

use egui::{ComboBox, Id, Ui};

use camcraft_app::machine::Kind;
use camcraft_app::part_in_spindle::{self, ApproachSide, Holding, MAX_H_REGISTER, MAX_SIZE_MM, SpindleDir, TableStation};
use camcraft_app::{model, setup_mount};

use crate::state::{CommandKind, State};

/// The group title.
pub(crate) const GROUP: &str = "Part in spindle";
pub(crate) const APPLY: &str = "Apply part in spindle";
pub(crate) const CLEAR: &str = "Clear part in spindle";

#[derive(Clone)]
struct Draft {
    setup: String,
    h_register: u32,
    stick_out: f64,
    collet_od: f64,
    station_tool: String,
    work_offset: usize,
    side: ApproachSide,
    spindle: SpindleDir,
}

/// Shown on a mill setup, or any setup that already states part-in-spindle mode.
pub(super) fn shown(state: &State, name: &str) -> bool {
    matches!(setup_mount::kind_of_setup(&state.world, Some(name)), Kind::Mill)
        || part_in_spindle::of(&state.world, Some(name)).is_some()
}

fn tool_names(state: &State) -> Vec<String> {
    model::named_entities(&state.world)
        .into_iter()
        .filter(|(_, e)| model::is_tool(&state.world, e))
        .map(|(n, _)| n)
        .collect()
}

fn initial_draft(state: &State, name: &str) -> Draft {
    let record = part_in_spindle::of(&state.world, Some(name));
    let holding = record.as_ref().map_or(
        Holding { h_register: 1, stick_out: 30.0, collet_od: 25.0 },
        |r| r.holding,
    );
    let tools = tool_names(state);
    let first_tool = tools.into_iter().next().unwrap_or_default();
    Draft {
        setup: name.to_owned(),
        h_register: holding.h_register,
        stick_out: holding.stick_out,
        collet_od: holding.collet_od,
        station_tool: first_tool,
        work_offset: 1,
        side: ApproachSide::MinusX,
        spindle: SpindleDir::M3,
    }
}

/// Draw the "Part in spindle" group for setup `name`.
pub(super) fn row(ui: &mut Ui, state: &mut State, name: &str) {
    let id = Id::unique("part_in_spindle_draft").with(name);
    let mut draft = ui.data_mut(|d| d.get_temp::<Draft>(id)).filter(|d| d.setup == name).unwrap_or_else(|| initial_draft(state, name));

    let mut h_val = f64::from(draft.h_register);
    ui.horizontal(|ui| {
        let lab = ui.label("Length offset register (H)");
        let field = super::fields::numeric::Field { decimals: Some(0), ..super::fields::numeric::Field::new(1.0) };
        super::fields::numeric::add(ui, &mut h_val, 1.0..=f64::from(MAX_H_REGISTER), field).labelled_by(lab.id);
    });
    draft.h_register = h_val.clamp(1.0, f64::from(MAX_H_REGISTER)).round() as u32;

    mm_row(ui, "Collet stick-out", &mut draft.stick_out, MAX_SIZE_MM);
    mm_row(ui, "Collet outer diameter", &mut draft.collet_od, MAX_SIZE_MM);

    let stated = part_in_spindle::of(&state.world, Some(name));
    ui.horizontal(|ui| {
        if ui.button(APPLY).clicked() {
            state.pending.push_back(CommandKind::SetPartInSpindle {
                setup: name.to_owned(),
                holding: Some(Holding {
                    h_register: draft.h_register,
                    stick_out: draft.stick_out,
                    collet_od: draft.collet_od,
                }),
            });
        }
        if stated.is_some() && ui.button(CLEAR).clicked() {
            state.pending.push_back(CommandKind::SetPartInSpindle {
                setup: name.to_owned(),
                holding: None,
            });
        }
    });

    if let Some(record) = stated {
        ui.separator();
        ui.label("Table stations");
        if record.stations.is_empty() {
            ui.weak("No table stations stated.");
        } else {
            for st in &record.stations {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} · G{} · {} · {}",
                        st.tool,
                        53 + st.work_offset,
                        st.side.word(),
                        st.spindle.word(),
                    ));
                    if ui.button(format!("Remove {}", st.tool)).clicked() {
                        state.pending.push_back(CommandKind::SetTableStation {
                            setup: name.to_owned(),
                            tool: st.tool.clone(),
                            station: None,
                        });
                    }
                });
            }
        }
        station_editor(ui, state, name, &mut draft);
    }

    ui.data_mut(|d| d.insert_temp(id, draft));
}

fn station_editor(ui: &mut Ui, state: &mut State, name: &str, draft: &mut Draft) {
    let tools = tool_names(state);
    if !tools.is_empty() && !tools.iter().any(|n| n == &draft.station_tool) {
        draft.station_tool = tools[0].clone();
    }
    ui.horizontal(|ui| {
        let lab = ui.label("Station tool");
        ComboBox::from_id_salt(("pis.tool", name))
            .selected_text(if draft.station_tool.is_empty() { "No tool" } else { &draft.station_tool })
            .show_ui(ui, |ui| {
                for tname in &tools {
                    ui.selectable_value(&mut draft.station_tool, tname.clone(), tname);
                }
            })
            .response
            .labelled_by(lab.id);
    });
    let mut off = draft.work_offset as f64;
    ui.horizontal(|ui| {
        let lab = ui.label("Work offset");
        let field = super::fields::numeric::Field { decimals: Some(0), ..super::fields::numeric::Field::new(1.0) };
        super::fields::numeric::add(ui, &mut off, 1.0..=99.0, field).labelled_by(lab.id);
    });
    draft.work_offset = off.clamp(1.0, 99.0).round() as usize;

    ui.horizontal(|ui| {
        let lab = ui.label("Approach side");
        ComboBox::from_id_salt(("pis.side", name))
            .selected_text(draft.side.word())
            .show_ui(ui, |ui| {
                for s in ApproachSide::ALL {
                    ui.selectable_value(&mut draft.side, s, s.word());
                }
            })
            .response
            .labelled_by(lab.id);
    });
    ui.horizontal(|ui| {
        let lab = ui.label("Spindle direction");
        ComboBox::from_id_salt(("pis.spindle", name))
            .selected_text(draft.spindle.word())
            .show_ui(ui, |ui| {
                for s in SpindleDir::ALL {
                    ui.selectable_value(&mut draft.spindle, s, s.word());
                }
            })
            .response
            .labelled_by(lab.id);
    });
    if ui.button("Set station").clicked() && !draft.station_tool.is_empty() {
        state.pending.push_back(CommandKind::SetTableStation {
            setup: name.to_owned(),
            tool: draft.station_tool.clone(),
            station: Some(TableStation {
                tool: draft.station_tool.clone(),
                work_offset: draft.work_offset,
                side: draft.side,
                spindle: draft.spindle,
            }),
        });
    }
}

fn mm_row(ui: &mut Ui, label: &str, v: &mut f64, max: f64) {
    ui.horizontal(|ui| {
        let lab = ui.label(label);
        let field = super::fields::numeric::Field { suffix: " mm", ..super::fields::numeric::Field::new(0.5) };
        super::fields::numeric::add(ui, v, 0.1..=max, field).labelled_by(lab.id);
    });
}
