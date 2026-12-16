//! The Issues card (#5503, revD slice 10): the bottom card under the view.
//! Its tab row has the Issues tab with the count of open issues, and the
//! Jobs and Checks tabs of #5504 (`jobs`, `checks`). The Issues
//! tab lists one row for each open issue (`rows`): the level as a glyph and
//! a word, the cause in one sentence, and one fix button that runs an
//! existing command or opens the page that fixes the cause. Folded, the
//! card is the Issues pill (`workspace::issues_fold`).
//! A row never softens a refusal: a post that the gate refuses shows as
//! "failed" in the error ink, and only the gate itself lifts it.
//! Provenance: our own code, specced from the revD mockups of 2026-11-29
//! (our design notes); no HSMWorks material involved.

pub(crate) mod check_class;
pub(crate) mod checks;
pub(crate) mod checks_cache;
mod edit_words;
pub(crate) mod jobs;
pub(crate) mod machine_reasons;
pub(crate) mod page_reasons;
pub(crate) mod prefs_reasons;
pub(crate) mod status_reasons;
pub(crate) mod rows;
pub(crate) mod same_offset;
pub(crate) mod separation_reason;
pub(crate) mod setup_refusals;
pub(crate) mod sim_rows;
pub(crate) mod stale_reason_cache;
pub(crate) mod stale_lines;
pub(crate) mod thread_fit_rows;
pub(crate) mod tool_library_reasons;

use egui::{Align, Layout, RichText, Ui};

use crate::actions;
use crate::egui_app::colorvision;
use crate::egui_app::layout::kit_button;
use crate::egui_app::theme::Tokens;
use crate::state::{CommandKind, SetupPage, State, UiTarget};
use rows::{Counts, Fix, IssueRow, Level};

/// The tabs of the card (#5503 Issues, #5504 Jobs and Checks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardTab {
    Issues,
    Jobs,
    Checks,
}

impl CardTab {
    const ALL: [CardTab; 3] = [CardTab::Issues, CardTab::Jobs, CardTab::Checks];

    /// The open tab: view state, kept in egui's memory (never a command).
    pub(crate) fn open(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp(Self::key())).unwrap_or(CardTab::Issues)
    }

    pub(crate) fn set_open(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Self::key(), self));
    }

    fn key() -> egui::Id {
        egui::Id::unique("issues-card-tab")
    }
}

/// Draw the card's body: the tab row, then the rows of the open tab.
pub(crate) fn draw(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    let rows = rows::collect(state);
    let counts = Counts::from_rows(&rows);
    let job_rows = jobs::collect(state);
    let check_rows = state.check_rows();
    let open = CardTab::open(ui.ctx());
    let mut cancel = false;
    ui.horizontal(|ui| {
        for tab in CardTab::ALL {
            let label = match tab {
                CardTab::Issues => format!("Issues {}", counts.total()),
                CardTab::Jobs => jobs::JobCounts::of(&job_rows).label(),
                CardTab::Checks => checks::label(&check_rows),
            };
            if ui.selectable_label(open == tab, label).clicked() {
                tab.set_open(ui.ctx());
            }
        }
        // The running job in the header, while another tab is open.
        if open != CardTab::Jobs
            && let Some(p) = state.gen_progress()
        {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| cancel = jobs::header(ui, &p, pal));
        }
    });
    ui.separator();
    if cancel {
        jobs::apply(state, jobs::JobAsk::CancelRunning);
    }
    match open {
        CardTab::Issues => {}
        CardTab::Jobs => {
            if let Some(ask) = jobs::draw(ui, state, pal) {
                jobs::apply(state, ask);
            }
            return;
        }
        CardTab::Checks => return checks::draw(ui, state, &check_rows, pal),
    }
    if rows.is_empty() {
        ui.label(RichText::new("No open issues.").color(pal.text_dim));
        return;
    }
    let mut asked = None;
    // #5887: the row the card was opened at is marked, and scrolled to once.
    let marked = state.issues_view.selected.clone();
    let mut scrolled = false;
    for row in &rows {
        let mark = row.operation().is_some() && row.operation() == marked.as_deref() && row.level == Level::Failed;
        let arrive = mark && state.issues_view.scroll;
        let (clicked, rect) = draw_row(ui, state, row);
        if arrive {
            ui.scroll_to_rect(rect, None);
            scrolled = true;
        }
        if clicked {
            asked = Some(row.fix.clone());
        }
    }
    if scrolled {
        state.issues_view.scroll = false;
    }
    match asked {
        // #6238: the tab is view state in egui's memory, so the card opens it.
        Some(Fix::ShowChecks) => CardTab::Checks.set_open(ui.ctx()),
        Some(fix) => apply(state, fix),
        None => {}
    }
}

/// One row, drawn by the kit's report card (#5953): the level and the
/// cause as its summary, the fix button at its right. The card's own
/// Report button opens the Report door; its Delete button cannot delete a
/// derived issue, so it says how the issue goes (a deviation, see
/// `docs/decisions/5953-kit-issues-card.md`).
/// Returns whether the fix button was clicked, and the row's rectangle.
fn draw_row(ui: &mut Ui, state: &mut State, row: &IssueRow) -> (bool, egui::Rect) {
    crate::egui_app::icons::ensure_kit_icons();
    let inks = colorvision::text_inks(ui, &state.session_prefs);
    let ink = match row.level {
        Level::Failed => inks.error,
        Level::Stale | Level::Review => inks.warn,
        Level::Note => ui.visuals().weak_text_color(),
    };
    let key = row.key();
    let open_id = ui.make_persistent_id(("issue-row-open", key.as_str()));
    let mut expanded = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let subject = row.subject().unwrap_or_default().to_owned();
    let fields = [("level", "Level", row.level.word()), ("subject", "Operation", subject.as_str())];
    let mut asked = None;
    let mut clicked = false;
    let mut card = egui::Rect::NOTHING;
    // The fix button first at the right, so a long cause never pushes it
    // out of the card; the kit's card takes the room that is left.
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = kit_button(ui, true, false, row.fix.label()).on_hover_text(hover(&row.fix));
            clicked = button.clicked();
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                card = solidcraft_ui_kit::report_card(
                    ui,
                    &key,
                    solidcraft_ui_kit::ReportCardSummary { title: &row.cause, subtitle: row.level.word(), icon: "warning", ink },
                    solidcraft_ui_kit::ReportCardDetails { fields: &fields, code: &row.cause },
                    &mut expanded,
                    "Copy the operation name",
                    |action, response| {
                        if response.clicked() {
                            asked = Some(action);
                        }
                    },
                )
                .rect;
            });
        });
    });
    ui.data_mut(|d| d.insert_temp(open_id, expanded));
    match asked {
        Some(solidcraft_ui_kit::ReportCardAction::Report) => state.report_open = true,
        Some(solidcraft_ui_kit::ReportCardAction::CopyPath) => ui.ctx().copy_text(subject),
        Some(solidcraft_ui_kit::ReportCardAction::Delete) => {
            *state.status = "An issue goes when its cause is fixed: it cannot be deleted".to_owned();
        }
        None => {}
    }
    (clicked, card)
}

/// What a fix button does, for its tooltip.
fn hover(fix: &Fix) -> String {
    match fix {
        Fix::Regenerate(n) => format!("Generate {n} again"),
        Fix::ChooseTool(n) => format!("Open {n} to choose its tool"),
        Fix::Open(n) => format!("Open {n}"),
        Fix::ChooseMachine(_) => "Open the setup's Machine page".to_owned(),
        Fix::ChoosePost(_) => "Open the setup's Post page".to_owned(),
        Fix::ChooseOffset(_) => "Open the setup's WCS page, where its work offset is picked".to_owned(),
        Fix::ShowRefusal => "Show the Post refused details".to_owned(),
        Fix::ShowFixture(n) => format!("Open {n} to see how its steel is judged"),
        Fix::ShowImportFailure => "Show the Import failed details".to_owned(),
        Fix::ToolLibrary(_) => "Open the tool library window".to_owned(),
        Fix::SetSeparation(_) => "Open the setup's Post page".to_owned(),
        Fix::ShowChecks => "Open the Checks tab, where the stock simulation's verdict is".to_owned(),
        Fix::ShowModel(n) => format!("Open {n}, where its alignment pick is"),
        Fix::OpenSettings => "Open the Settings window, where a pick or Apply writes the file again".to_owned(),
        Fix::Dismiss(_) => "Remove this row; the failure stays in the log".to_owned(),
        Fix::Reselect(n) => format!("Open {n} to choose its geometry again"),
    }
}

/// Run a row's fix: an existing command, or the page of the cause.
pub(crate) fn apply(state: &mut State, fix: Fix) {
    match fix {
        Fix::Regenerate(name) => state.generate_operation(&name),
        Fix::ChooseTool(name) | Fix::Open(name) => {
            actions::target(state, UiTarget::Operation(name.clone()));
            state.pending.push_back(CommandKind::Select(Some(name)));
        }
        Fix::ChooseMachine(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Machine)),
        Fix::ChoosePost(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Post)),
        // #6385: the WCS page belongs to the active setup, so it becomes active first.
        Fix::ChooseOffset(setup) => {
            state.pending.push_back(CommandKind::ActivateSetup(Some(setup)));
            actions::target(state, UiTarget::Wcs);
        }
        Fix::ToolLibrary(_) => state.open_tool_library(),
        Fix::ShowFixture(name) | Fix::ShowModel(name) => actions::target(state, UiTarget::Model(name)),
        Fix::ShowRefusal => {
            if let Some(refusal) = state.post_refusal.as_mut() {
                refusal.recall();
            }
        }
        Fix::ShowImportFailure => {
            if let Some(failure) = state.import_failure.as_mut() {
                failure.notice_open = true;
            }
        }
        Fix::SetSeparation(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Post)),
        // The open tab is view state: `draw` opens it, as it holds the context.
        Fix::ShowChecks => {}
        // #6303: the Settings window is the place a pick or Apply retries.
        Fix::OpenSettings => super::settings_window::open(state),
        Fix::Dismiss(area) => state.dismiss_reason(&area),
        // #6387: the same page as Open; the geometry is chosen there.
        Fix::Reselect(name) => apply(state, Fix::Open(name)),
    }
}
