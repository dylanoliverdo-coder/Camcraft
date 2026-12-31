//! The bodies of the Setup home's groups: the pages of before, each in its
//! place. A body draws and queues; it holds no state of its own.
//! Provenance: our own page design; no vendor material.

use egui::Ui;

use camcraft_app::{setup, setup_mount, setup_stock, stock_proposal};

use crate::state::{State, UiTarget};

use super::super::issues_card::{rows::Fix, setup_refusals::MODEL_ORIGIN_RIGHT};
use super::super::layout::{self, group, group_open};
use super::super::{
    fixtures_page, machine_grid, setup_orient_pick, setup_part_in_spindle_row, setup_relative_pick, setup_settings_page, setup_sheet_job_row,
    setup_stock_pick, setup_wcs_pick, setup_workholding_row, stock_page, tool_list_page, wcs_footer, wcs_page, wcs_pick_row,
};

/// The button of a setup that has no machine yet.
const CHOOSE_MACHINE: &str = "Choose machine\u{2026}";

/// One primary button on the page at a time: while a stock is proposed, that is
/// "Use this stock".
fn choose_machine(ui: &mut Ui, primary: bool) -> egui::Response {
    if primary { layout::kit_primary(ui, true, CHOOSE_MACHINE) } else { layout::button(ui, CHOOSE_MACHINE) }
}

/// What the open group says of a machine that the user did not choose.
pub(in crate::egui_app) const DEFAULT_MACHINE: &str = "This is your default machine. Change it when the job runs on another one.";

/// The machine and the post, each with the window that changes it.
pub(super) fn machine(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    if super::checklist::machine(state, ctx).0 == super::Check::Open
        && choose_machine(ui, !stock_proposal::of_setup(&state.world, ctx)).on_hover_text("Open the Machines window for this setup").clicked()
    {
        state.open_machines_window(ctx.unwrap_or_default());
    }
    if super::checklist::default_machine(state, ctx) {
        layout::note(ui, DEFAULT_MACHINE);
    }
    setup_settings_page::summary_rows(ui, state, ctx.unwrap_or_default());
    fixtures_page::table_rows(ui, state, ctx);
}

/// The facts of the machine file, and the part held in the spindle.
pub(super) fn machine_more(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    if let (_, Some(m)) = setup_mount::machine_of(&state.world, ctx) {
        machine_grid::machine_grid(ui, &m, state.units(), &[]);
    }
    // #4487: part-in-spindle mode and table stations, on a milling setup.
    if let Some(name) = ctx.filter(|n| setup_part_in_spindle_row::shown(state, n)) {
        group_open(ui, setup_part_in_spindle_row::GROUP, None, false, |ui| setup_part_in_spindle_row::row(ui, state, name));
    }
}

/// The stock, and for a later setup where it comes from (#320).
pub(super) fn stock(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    if let Some(name) = ctx.filter(|n| setup_stock::previous(&state.world, n).is_some()) {
        setup_stock_pick::picker(ui, state, name);
    }
    stock_page::stock_body(ui, state);
    // How the part lies: before any vise.
    if let Some(name) = ctx {
        super::part_turn::rows(ui, state, name);
    }
}

pub(super) fn stock_more(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    stock_page::stock_more(ui, state);
    // #3070: the guided sheet job, on a milling setup.
    if let Some(name) = ctx.filter(|n| setup_sheet_job_row::shown(state, n)) {
        group(ui, setup_sheet_job_row::GROUP, None, |ui| setup_sheet_job_row::row(ui, state, name));
    }
}

/// The work offset by the name that the control uses, the point that the zero
/// sits on, and where it is now, in words (#870).
pub(super) fn work_zero(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    setup_wcs_pick::picker(ui, state, ctx);
    wcs_page::zero_body(ui, state);
    wcs_footer::origin_line(ui, state);
    if setup::wcs_entity(&state.world, ctx).is_none()
        && layout::button(ui, MODEL_ORIGIN_RIGHT).on_hover_text("Set the work zero at the model origin").clicked()
    {
        super::super::issues_card::apply(state, Fix::KeepModelOrigin(ctx.unwrap_or_default().to_owned()));
    }
}

/// How the part sits in the setup (a flip is the first fact of a second
/// setup), then the zero from features and by numbers, and the turn of its
/// axes.
pub(super) fn work_zero_more(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    if let Some(name) = ctx {
        group(ui, setup_settings_page::ORIENTATION, None, |ui| {
            layout::note(ui, setup_settings_page::ORIENT_HELP);
            // #771: plane orientation and orientation point.
            setup_orient_pick::section(ui, state, name);
            setup_relative_pick::picker(ui, state, name);
        });
        // #1926: the feature picks that set the origin and the axes.
        group(ui, wcs_pick_row::GROUP, None, |ui| wcs_pick_row::row(ui, state, name));
    }
    wcs_page::zero_more(ui, state);
}

/// The tools that the setup's operations use. A tool can also come from an
/// operation page, so nothing here holds the work.
pub(super) fn tools(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    tool_list_page::tool_table(ui, state, ctx);
    if layout::button(ui, "Open tool library\u{2026}").clicked() {
        crate::actions::target(state, UiTarget::Tool(String::new()));
    }
}

/// The times and travels, and the exports.
pub(super) fn tools_more(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    tool_list_page::times_and_exports(ui, state, ctx);
}

pub(super) fn workholding(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    fixtures_page::fixtures_section(ui, state, ctx);
    // #1031: the speed limit of the chuck, on a turning setup.
    if let Some(name) = ctx.or(setup::active(&state.world).as_deref()).map(str::to_owned).filter(|n| setup_workholding_row::shown(state, n)) {
        group(ui, setup_settings_page::HOLDING_GROUP, None, |ui| setup_workholding_row::row(ui, state, &name));
    }
}
