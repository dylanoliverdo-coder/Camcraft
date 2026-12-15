//! New setup guide over our existing setup commands and form controls (#4568).

use camcraft_app::geometry::Point3;
use camcraft_app::units::{self, Unit};
use egui::{Id, ScrollArea, Ui};

use crate::state::guided_setup::{GuidedSetup, Step};
use crate::state::{CommandKind, State};

use super::fields::{combo_owned, num_row};
use super::layout::{self, guide, note, prop_row};

pub(super) const ENTRY: &str = "Guided setup…";
pub(super) const TITLE: &str = "Guided setup: New setup";
/// The body of every page has this height at most, and exactly this height when the window allows it.
const BODY_HEIGHT: f32 = 300.0;
/// Rows reserved for the error and the "not yet" hint above the buttons.
const STATUS_LINES: f32 = 2.0;
pub(super) const SET_STOCK_WCS: &str = "Set stock and WCS now";
pub(super) const CONFIRM: &str = "I understand these changes affect unassigned operations";

pub(super) fn entry(ui: &mut Ui, state: &mut State) {
    if layout::button(ui, ENTRY).clicked() {
        super::machines_pane::refresh(state);
        let machines = state
            .machines_pane
            .list
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|entry| entry.is_valid())
            .map(|entry| {
                (
                    super::machine_page::library_label(entry),
                    entry.source.clone(),
                )
            })
            .collect();
        state.setups_ui.guide = Some(GuidedSetup::new(state, machines));
    }
}

pub(super) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(mut draft) = state.setups_ui.guide.take() else {
        return;
    };
    let _span = crate::frame_cost::span("ui/guided_setup");
    draft.refresh_scope(state);
    draft.sync_post(state);
    let unit = state.units();
    let step = draft.step;
    let pages = draft.pages();
    let index = pages.iter().position(|s| *s == step).unwrap_or(0);
    let width = (ctx.viewport_rect().width() - 32.0).clamp(220.0, 570.0);
    // One size for every page (#5393): the same body and status height, so Back, Next and Finish stay put.
    let height = (ctx.viewport_rect().height() - 204.0).clamp(100.0, BODY_HEIGHT);
    let status = ctx.global_style().spacing.interact_size.y * STATUS_LINES;
    let response = super::window_chrome::modal(ctx, Id::unique("guided-new-setup")).show(ctx, |ui| {
        ui.set_width(width);
        guide::modal_title(ui, TITLE);
        guide::heading(
            ui,
            index + 1,
            pages.len(),
            step.title(),
            draft.focus_step,
        );
        draft.focus_step = false;
        ScrollArea::vertical()
            .id_salt(step.title())
            .min_scrolled_height(height)
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| match step {
                Step::Machine => machine(ui, &mut draft),
                Step::Stock => stock(ui, unit, &mut draft),
                Step::Origin => origin(ui, unit, &mut draft),
                Step::Review => review(ui, unit, &mut draft),
            });
        let blocked = draft.validation(state).err().map(str::to_owned);
        ui.allocate_ui(egui::vec2(width, status), |ui| {
            ui.set_min_size(egui::vec2(width, status));
            if let Some(error) = &draft.finish_error {
                super::error_text::error_text(ui, ui.visuals().error_fg_color, error);
            }
            if let Some(why) = &blocked {
                guide::hint(ui, why);
            }
        });
        guide::navigation_bar(ui, index == 0, step == Step::Review, blocked.as_deref())
    });
    if response.should_close() || matches!(response.inner, Some(guide::Direction::Cancel)) {
        return;
    }
    match response.inner {
        Some(guide::Direction::Back) => {
            if let Some(&back) = index.checked_sub(1).and_then(|i| pages.get(i)) {
                draft.go_to(back);
            }
        }
        Some(guide::Direction::Next) => {
            if let Some(&next) = pages.get(index + 1) {
                draft.go_to(next);
            }
        }
        Some(guide::Direction::Finish) => state.pending.push_back(CommandKind::FinishGuidedSetup),
        _ => {}
    }
    if draft.focus_step {
        ctx.request_repaint();
    }
    state.setups_ui.guide = Some(draft);
}

fn machine(ui: &mut Ui, draft: &mut GuidedSetup) {
    note(
        ui,
        "Choose the machine for the new setup. Selecting a machine here does not change the document's machine or another setup's machine.",
    );
    prop_row(ui, "Machine", |ui| {
        combo_owned(
            ui,
            "guided_setup_machine",
            &mut draft.machine_index,
            &draft.machine_names,
        );
    });
    note(ui, format!("Document machine: {}", draft.document_machine));
    prop_row(ui, "Post processor", |ui| {
        combo_owned(
            ui,
            "guided_setup_post",
            &mut draft.post_index,
            &draft.post_names,
        );
    });
    note(
        ui,
        if draft.post_index == 0 {
            "This setup uses the document's post. Check that the post supports the selected machine."
        } else {
            "This setup posts with the chosen post. The machine's own post is the default."
        },
    );
    layout::checkbox(ui, &mut draft.set_stock_wcs, SET_STOCK_WCS);
    note(
        ui,
        "Off skips the Stock and Work origin pages. The setup then uses the defaults until you edit them.",
    );
}

fn stock(ui: &mut Ui, unit: Unit, draft: &mut GuidedSetup) {
    note(
        ui,
        "Stock is the material to cut. The guide can place an axis-aligned block.",
    );
    note(
        ui,
        if draft.first {
            "The first setup uses the document stock if one is already defined."
        } else {
            "A new setup has its own stock. Use regular New setup to carry stock and the work origin over."
        },
    );
    layout::checkbox(
        ui,
        &mut draft.set_block,
        if draft.first {
            "Replace stock with a block"
        } else {
            "Define a block"
        },
    );
    if draft.set_block {
        for (label, size) in ["X size", "Y size", "Z size"]
            .into_iter()
            .zip(&mut draft.block_size)
        {
            prop_row(ui, label, |ui| num_row(ui, unit, size));
        }
        note(
            ui,
            "X and Y place the centre of the block. Z sets the bottom face.",
        );
        coordinates(
            ui,
            unit,
            ["Centre X", "Centre Y", "Bottom Z"],
            &mut draft.block_position,
        );
    }
}

fn origin(ui: &mut Ui, unit: Unit, draft: &mut GuidedSetup) {
    note(
        ui,
        "The work origin is the program zero. Enter its X, Y, and Z position in this setup. The orientation stays the same.",
    );
    note(
        ui,
        if draft.first {
            "The first setup uses the document's G54 origin unless you replace it here."
        } else {
            "The work origin belongs to this setup. If left unset, it defaults to XYZ zero."
        },
    );
    layout::checkbox(ui, &mut draft.set_origin, "Place the origin at XYZ");
    if draft.set_origin {
        coordinates(
            ui,
            unit,
            ["Origin X", "Origin Y", "Origin Z"],
            &mut draft.origin,
        );
    }
    note(
        ui,
        "Use the regular editor for viewport picks or a change to the orientation.",
    );
}

fn coordinates(ui: &mut Ui, unit: Unit, labels: [&str; 3], point: &mut Point3) {
    for (label, coordinate) in labels
        .into_iter()
        .zip([&mut point.x, &mut point.y, &mut point.z])
    {
        prop_row(ui, label, |ui| num_row(ui, unit, coordinate));
    }
}

fn review(ui: &mut Ui, unit: Unit, draft: &mut GuidedSetup) {
    value(
        ui,
        "New setup",
        draft.name.as_deref().unwrap_or("Automatic name"),
    );
    let machine = if draft.machine_index == 0 {
        format!("Follows the document ({})", draft.document_machine)
    } else {
        format!(
            "{} — this setup only",
            draft
                .machine_names
                .get(draft.machine_index)
                .map_or("", String::as_str)
        )
    };
    value(ui, "Machine", machine);
    value(
        ui,
        "Post",
        draft
            .post_names
            .get(draft.post_index)
            .filter(|_| draft.post_index != 0)
            .cloned()
            .unwrap_or_else(|| "Follows the document".to_owned()),
    );
    if draft.block_set() {
        value(
            ui,
            "Stock",
            format!("Block: {}", lengths(draft.block_size, unit)),
        );
        let p = draft.block_position;
        value(ui, "Block centre X, Y", lengths([p.x, p.y], unit));
        value(ui, "Block bottom Z", lengths([p.z], unit));
    } else {
        value(
            ui,
            "Stock",
            if draft.first {
                "Keep document stock, if defined"
            } else {
                "Leave stock unset"
            },
        );
    }
    if draft.origin_set() {
        let p = draft.origin;
        value(ui, "Work origin", lengths([p.x, p.y, p.z], unit));
        note(ui, "The orientation stays the same.");
    } else {
        value(
            ui,
            "Work origin",
            if draft.first {
                "Keep the document's G54, if placed"
            } else {
                "Leave unset (XYZ zero)"
            },
        );
    }
    if draft.needs_confirmation() {
        note(
            ui,
            "Existing unassigned operations use the first setup. These changes also apply to those operations.",
        );
        layout::checkbox(ui, &mut draft.confirm, CONFIRM);
    }
    note(
        ui,
        "Finish creates and activates the new setup in one undo step.",
    );
}

fn lengths<const N: usize>(coords: [f64; N], unit: Unit) -> String {
    let parts = coords.map(|n| units::len(n, unit, 3));
    format!("{} {}", parts.join(", "), unit.suffix())
}

fn value(ui: &mut Ui, label: &str, text: impl Into<String>) {
    prop_row(ui, label, |ui| layout::note(ui, text));
}
