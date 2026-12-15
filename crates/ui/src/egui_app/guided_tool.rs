//! Guided creation over CamCraft's own tool editor and library controls (#4567).

use egui::{Id, ScrollArea, Ui};

use crate::state::guided_tool::{GuidedTool, Review, Start, Step, UNAVAILABLE_TYPE};
use crate::state::{CommandKind, State, is_spun_kind};

use super::fields::search_combo_owned;
use super::layout::{self, CTRL_W, group_open, guide, note, prop_row, text_row};
use super::tool_library_dialog::assembly_group::short;
use super::{tool_preview, tool_settings_grid as rows};

pub(super) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(mut draft) = state.guided_tool.take() else {
        return;
    };
    let _span = crate::frame_cost::span("ui/guided_tool");
    let step = draft.step;
    let index = match step {
        Step::Start => 0,
        Step::Cutter => 1,
        Step::Holder => 2,
        Step::Review => 3,
    };
    let width = (ctx.viewport_rect().width() - 32.0).clamp(220.0, 680.0);
    let height = (ctx.viewport_rect().height() - 176.0).max(100.0);
    let response = super::window_chrome::modal(ctx, Id::unique("guided-new-tool")).show(ctx, |ui| {
        ui.set_width(width);
        guide::modal_title(ui, "Guided setup: New tool");
        let name = match step {
            Step::Start => "Starting point",
            Step::Cutter => "Cutter geometry",
            Step::Holder => "Holder and stick-out",
            Step::Review => "Review and add",
        };
        guide::heading(ui, index + 1, Step::ALL.len(), name, draft.focus_step);
        draft.focus_step = false;
        let blocked = ScrollArea::vertical()
            .id_salt(name)
            .max_height(height)
            .show(ui, |ui| match step {
                Step::Start => start(ui, state, &mut draft),
                Step::Cutter => {
                    cutter(ui, state, &mut draft);
                    None
                }
                Step::Holder => {
                    holder(ui, state, &mut draft);
                    None
                }
                Step::Review => review(ui, state, &mut draft),
            })
            .inner;
        if let Some(error) = &draft.finish_error {
            super::error_text::error_text(ui, ui.visuals().error_fg_color, error);
        }
        guide::navigation(ui, index == 0, step == Step::Review, blocked.as_deref())
    });
    if response.should_close() || matches!(response.inner, Some(guide::Direction::Cancel)) {
        return;
    }
    match response.inner {
        Some(guide::Direction::Next) => {
            if let Some(&next) = Step::ALL.get(index + 1) {
                draft.go_to(next);
            }
        }
        Some(guide::Direction::Back) => {
            if let Some(&back) = index.checked_sub(1).and_then(|i| Step::ALL.get(i)) {
                draft.go_to(back);
            }
        }
        Some(guide::Direction::Finish) => state.pending.push_back(CommandKind::FinishGuidedTool),
        _ => {}
    }
    if draft.focus_step {
        ctx.request_repaint();
    }
    state.guided_tool = Some(draft);
}

fn start(ui: &mut Ui, state: &State, draft: &mut GuidedTool) -> Option<String> {
    let before = draft.start;
    layout::radio_value(
        ui,
        &mut draft.start,
        Start::Empty,
        "Start with an empty draft",
    );
    layout::radio_value(
        ui,
        &mut draft.start,
        Start::Catalog,
        "Start from a catalog tool",
    );
    layout::radio_value(
        ui,
        &mut draft.start,
        Start::Document,
        "Copy a document tool",
    );
    if draft.start != before {
        draft.set_source(state, None);
    }
    let label = match draft.start {
        Start::Empty => {
            note(
                ui,
                "Start with the same defaults as the regular New tool editor.",
            );
            return None;
        }
        Start::Catalog => {
            note(
                ui,
                "The catalog is read-only. Changes apply to the new document tool.",
            );
            "Catalog tool"
        }
        Start::Document => {
            note(
                ui,
                "Start from a tool with no separate body, drawn cutter or linked components. Use Duplicate in the tool library for a full copy.",
            );
            "Document tool"
        }
    };
    let choices = draft.display.sources(state, draft.start, label);
    let before = draft
        .source
        .as_ref()
        .and_then(|source| {
            choices
                .tools
                .iter()
                .position(|(name, _)| name == &source.name)
        })
        .map_or(0, |i| i + 1);
    let mut selected = before;
    prop_row(ui, label, |ui| {
        search_combo_owned(ui, "source_tool", &mut selected, &choices.names)
    });
    if selected != before {
        let source = selected.checked_sub(1).and_then(|i| choices.tools.get(i));
        draft.set_source(state, source.map(|(name, tool)| (name.as_str(), tool)));
    }
    if draft.source.is_some() {
        draft.copy_refusal(state).map(str::to_owned)
    } else if choices.tools.is_empty() {
        Some(format!(
            "No compatible {} is available.",
            label.to_lowercase()
        ))
    } else {
        Some(format!("Choose a {} first.", label.to_lowercase()))
    }
}

fn cutter(ui: &mut Ui, state: &mut State, guide: &mut GuidedTool) {
    use crate::machine_modes::{MACHINE_MODES, tool_kind_offered_for};

    let kinds = guide.display.kinds(state, |mounted| {
        rows::type_choices(None, |kind| tool_kind_offered_for(kind, &MACHINE_MODES, mounted))
    });
    std::mem::swap(&mut state.tool_ui, &mut guide.draft);
    let fields = |ui: &mut Ui, state: &mut State| {
        text_row(
            ui,
            "Name",
            &mut state.tool_ui.name,
            "guided_tool_name",
            CTRL_W * 1.3,
        );
        let current = rows::kind_name(state.tool_ui.kind);
        if !rows::type_row_with(ui, state, &kinds, Some(current)) {
            note(ui, UNAVAILABLE_TYPE);
        }
        rows::diameter_row(ui, state);
        rows::corner_row(ui, state);
        rows::flute_row(ui, state);
        group_open(ui, "Advanced cutter geometry", None, false, |ui| {
            rows::kind_specific(ui, state);
            rows::shank_rows(ui, state);
            rows::centre_cutting_row(ui, state);
        });
    };
    let mut drawing = |ui: &mut Ui, state: &State| {
        tool_preview::draw_cutter(ui, guide.display.cutter(&state.tool_ui), state.units());
    };
    if ui.available_width() >= 540.0 {
        ui.columns(2, |columns| {
            fields(&mut columns[0], state);
            drawing(&mut columns[1], state);
        });
    } else {
        fields(ui, state);
        drawing(ui, state);
    }
    std::mem::swap(&mut state.tool_ui, &mut guide.draft);
}

fn holder(ui: &mut Ui, state: &State, guide: &mut GuidedTool) {
    let choices = guide.display.holders(is_spun_kind(guide.draft.tool_kind()));
    let mut selected = choices
        .picks
        .iter()
        .position(|pick| *pick == guide.holder)
        .unwrap_or(0);
    prop_row(ui, "Holder", |ui| {
        search_combo_owned(ui, "guided_holder", &mut selected, &choices.names)
    });
    if let Some(pick) = choices.picks.get(selected)
        && *pick != guide.holder
    {
        guide.holder = pick.clone();
    }
    group_open(ui, "Stand-in holder cylinder", None, false, |ui| {
        rows::holder_cylinder(ui, state.units(), &mut guide.draft);
    });

    match guide.review(state) {
        Ok((review, clamp)) => assembly(ui, state, review, clamp),
        Err(error) => {
            note(ui, error);
        }
    }
}

fn review(ui: &mut Ui, state: &mut State, guide: &mut GuidedTool) -> Option<String> {
    let filename = state
        .project_path
        .as_deref()
        .and_then(|path| path.file_name());
    let document = filename
        .map(|name| name.to_string_lossy())
        .unwrap_or("Untitled".into());
    value(
        ui,
        "Destination",
        format!("Document tool library ({document})"),
    );
    let units = state.units();
    value(ui, "Tool name", guide.draft.name.trim());
    value(ui, "Cutter type", rows::kind_name(guide.draft.kind));
    value(
        ui,
        "Cutter size",
        format!("{} {}", short(guide.draft.diameter, units), units.suffix()),
    );

    layout::checkbox(
        ui,
        &mut guide.edit_cutting_data,
        "Edit cutting data (optional)",
    );
    if guide.edit_cutting_data {
        note(ui, "Changes stay in the draft until you finish.");
        std::mem::swap(&mut state.tool_ui, &mut guide.draft);
        rows::cutting(ui, state);
        std::mem::swap(&mut state.tool_ui, &mut guide.draft);
    }
    match guide.review(state) {
        Ok((review, clamp)) => {
            value(ui, "Tool number", format!("T{}", review.number));
            assembly(ui, state, review, clamp);
            if let Some(warning) = &review.warning {
                note(ui, warning);
            }
            None
        }
        Err(error) => Some(error.to_owned()),
    }
}

fn assembly(ui: &mut Ui, state: &State, review: &Review, clamp: Option<&str>) {
    let units = state.units();
    if let Some(holder) = &review.holder {
        let length = |v| format!("{} {}", short(v, units), units.suffix());
        value(ui, "Holder to add", &holder.entry);
        value(ui, "Stick-out", length(holder.projection));
        value(ui, "Holder gauge length", length(holder.gauge_len));
        value(
            ui,
            "Gauge length",
            length(holder.gauge_len + holder.projection),
        );
        if let Some(text) = clamp {
            note(ui, text);
        }
    } else {
        value(ui, "Holder to add", "No library holder");
        note(
            ui,
            "No library gauge length or clamping result applies. The stand-in cylinder is used if specified.",
        );
    }
    if let Some(text) = &review.note {
        note(ui, text);
    }
}

fn value(ui: &mut Ui, label: &str, text: impl Into<egui::WidgetText>) {
    prop_row(ui, label, |ui| layout::list_row(ui, text));
}
