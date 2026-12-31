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
pub(crate) mod apply_reasons;
pub(crate) mod causes;
pub(crate) mod checks;
pub(crate) mod checks_cache;
mod counts;
mod edit_words;
mod entry_lines;
pub(crate) mod edm_reasons;
pub(crate) mod fixture_box_rows;
pub(crate) mod seat_rows;
mod block_rows; // #9357
pub(crate) mod one_piece_rows; // #9632
pub(crate) mod fixture_cover;
pub(crate) mod gap_rows;
pub(crate) mod jobs;
pub(crate) mod machine_reasons;
mod op_rows;
mod suppressed_rows;
pub(crate) mod page_reasons;
pub(crate) mod refusal_field;
pub(crate) mod prefs_reasons;
pub(crate) mod status_reasons;
pub(crate) mod stock_reasons;
pub(crate) mod stock_corner_row;
pub(crate) mod rows;
mod row_card;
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

/// The sections of the card (#5503 Issues, #5504 Jobs and Checks). Flow
/// slice 24 (D3): one list, no tab row; the sections stand one under the
/// other and their old tab words head them. `set_open` (a fix, a test)
/// still names the section it wants: the card scrolls it into view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardTab {
    Jobs,
    Checks,
}

impl CardTab {
    /// The section asked for last: view state, kept in egui's memory.
    fn asked(ctx: &egui::Context) -> Option<Self> {
        ctx.data(|d| d.get_temp(Self::key()))
    }

    pub(crate) fn set_open(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Self::key(), self));
    }

    fn key() -> egui::Id {
        egui::Id::unique("issues-card-tab")
    }
}

/// A section's heading; a click on it, or a fix that asks for the section,
/// scrolls it into view.
fn heading(ui: &mut Ui, tab: CardTab, words: &str, pal: &Tokens) {
    let r = ui.add(egui::Label::new(RichText::new(words).color(pal.text_dim).strong()).sense(egui::Sense::click()));
    if r.clicked() {
        tab.set_open(ui.ctx());
    }
    if CardTab::asked(ui.ctx()) == Some(tab) {
        ui.scroll_to_rect(r.rect, Some(Align::TOP));
        ui.ctx().data_mut(|d| d.remove::<CardTab>(CardTab::key()));
    }
}

/// Draw the card's body (flow slice 24, D3): the counts in words, then one
/// list - the jobs that run or wait (so a Cancel is in view), the issue
/// rows, then the checks.
pub(crate) fn draw(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    let rows = rows::collect(state);
    let counts = Counts::from_rows(&rows);
    let job_rows = jobs::collect(state);
    let check_rows = state.check_rows();
    let words = counts.text();
    ui.label(RichText::new(if words.is_empty() { "No open issues.".to_owned() } else { words }).color(pal.text_dim));
    ui.separator();
    // Only while work runs or waits: an ended job is a state of its row (D3).
    if live_jobs(state) > 0 {
        heading(ui, CardTab::Jobs, &jobs::JobCounts::of(&job_rows).label(), pal);
        if let Some(ask) = jobs::draw(ui, state, pal) {
            jobs::apply(state, ask);
        }
        ui.add_space(6.0);
    }
    issue_rows(ui, state, &rows);
    ui.add_space(6.0);
    heading(ui, CardTab::Checks, &checks::label(&check_rows), pal);
    checks::draw(ui, state, &check_rows, pal);
}

/// How many jobs run or wait now (the generation, the queue, a post).
pub(crate) fn live_jobs(state: &State) -> usize {
    jobs::collect(state).iter().filter(|r| matches!(r.kind, jobs::JobKind::Running(_) | jobs::JobKind::Queued(_) | jobs::JobKind::Post(_))).count()
}

/// The issue rows, the marked one scrolled to once, and the fix asked for.
fn issue_rows(ui: &mut Ui, state: &mut State, rows: &[IssueRow]) {
    let mut asked = None;
    // #5887: the row the card was opened at is marked, and scrolled to once.
    let marked = state.issues_view.selected.clone();
    let mut scrolled = false;
    for row in rows {
        let mark = row.operation().is_some() && row.operation() == marked.as_deref() && row.level == Level::Failed;
        let arrive = mark && state.issues_view.scroll;
        let (clicked, rect) = draw_row(ui, state, row, &mut asked);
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
        // #6442: the field request is view state too, so the card runs it.
        Some(Fix::Field(name, key)) => refusal_field::open(state, ui.ctx(), &name, key),
        Some(fix) => apply(state, fix),
        None => {}
    }
}

/// One row (`row_card`, the walk of 22 Dec): the level and the cause, wrapped,
/// then the fix button first and Report, all inside the row's box. A
/// derived issue cannot be deleted, so the row has no delete.
/// A row that asks a question has its second answer beside the fix; it goes to `show`.
/// The opened row lists the findings of the operation, one line for each
/// cause, with a "Show move" that goes to `show`.
/// Returns whether the fix button was clicked, and the row's rectangle.
fn draw_row(ui: &mut Ui, state: &mut State, row: &IssueRow, show: &mut Option<Fix>) -> (bool, egui::Rect) {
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
    let was_open = expanded;
    let subject = row.subject().unwrap_or_default().to_owned();
    let subtitle = row.subtitle();
    let icon = if row.say.stops || row.level == Level::Failed { "error" } else { "warning" };
    let summary = row_card::Summary { title: row.title(), subtitle: &subtitle, icon, ink, cause: &row.cause };
    let name = (!subject.is_empty()).then_some("Copy the operation name");
    let mut clicked = false;
    let (asked, card) = row_card::draw(ui, &key, &summary, &mut expanded, name, |ui| {
        if let Fix::OnePiece(ask) = &row.fix {
            *show = one_piece_rows::buttons(ui, ask).or(show.take());
            return;
        }
        // Right to left: the second answer, then the fix, so the fix reads first.
        // Confirming model zero is only an option before placement.
        if let Some(other) = row.fix.or_else()
            && !matches!(&other, Fix::KeepModelOrigin(s) if camcraft_app::setup::wcs_entity(&state.world, (!s.is_empty()).then_some(s.as_str())).is_some())
            && kit_button(ui, true, false, other.label()).on_hover_ui(|ui| {
                ui.label(hover(&other));
            }).clicked()
        {
            *show = Some(other);
        }
        // The tooltip is built only while hovered: no text on a still frame.
        clicked = kit_button(ui, true, false, seat_rows::label(state, &row.fix)).on_hover_ui(|ui| {
            ui.label(hover(&row.fix));
        }).clicked();
    });
    ui.data_mut(|d| d.insert_temp(open_id, expanded));
    if expanded && let Some(op) = row.operation().filter(|_| !row.say.groups.is_empty()) {
        let top = ui.cursor().min;
        for g in row.say.groups.iter() {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if kit_button(ui, true, false, "Show move").clicked() {
                        *show = Some(Fix::ShowMove(op.to_owned(), g.first));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(g.line()).truncate());
                    });
                });
            });
        }
        // The list stands below the card's details: bring it into view once.
        if !was_open {
            ui.scroll_to_rect(egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top())), None);
        }
    }
    if asked.report {
        state.report_open = true;
    }
    if asked.copy_name {
        ui.ctx().copy_text(subject);
    }
    (clicked, card)
}

/// What a fix button does, for its tooltip.
fn hover(fix: &Fix) -> String {
    match fix {
        Fix::Regenerate(n) => format!("Generate {n} again"),
        Fix::ChooseTool(n) => format!("Open {n} to choose its tool"),
        Fix::Open(n) => format!("Open {n}"),
        Fix::Field(n, _) => format!("Open {n} at the field to correct"),
        Fix::ShowMove(n, _) => format!("Show the move of {n} in the view"),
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
        Fix::Dismiss(_) => "Remove this row from Issues".to_owned(),
        Fix::Reselect(n) => format!("Open {n} to choose its geometry again"),
        Fix::ShowStockSource(_) => "Open the Stock group of the setup, where its stock source is set".to_owned(),
        Fix::ConfirmGap(n) => format!("The gap under {n} is there on the machine too. Another gap asks again"),
        Fix::SeatFixture(n) => format!("Move {n} to the stock that reaches this setup and close its jaws on it (one undo step)"),
        Fix::ConfirmSeat(n) => format!("You compared the model with the machine: {n} stands as drawn, and the part lies right on it. A change of the stock, a part or a fixture asks again"),
        Fix::ConfirmHeld(n) => format!("Something that is not in the model holds the part over {n}. The post says it with each program. A change of the stock or of {n} asks again"),
        Fix::ConfirmHang(n) => format!("Nothing carries the part in {n}: its jaws hold it at this height. A change of the stock or of {n} asks again"),
        Fix::SetWorkZero(_) => "Open the Work zero group of the setup".to_owned(),
        Fix::KeepModelOrigin(_) => "Set the work zero at the model origin: it stays there, and this row goes".to_owned(),
        Fix::CheckStock(_) => "Open the stock of the setup, to use it or to set it".to_owned(),
        Fix::OnePiece(_) => String::new(), // each of its buttons has its own
    }
}

/// The work zero of `setup` goes to the model origin. The command sets the zero of the
/// active setup, so the setup becomes active first, on its page; a setup that did not
/// become active keeps the other one's zero as it is (`place_picked_zero`).
fn keep_model_origin(state: &mut State, setup: String) {
    let again = setup.clone();
    if state.hold_for_typing(move |s| keep_model_origin(s, again)) {
        return;
    }
    let of = Some(setup.clone()).filter(|s| !s.is_empty());
    if crate::setup_groups::page_setup(state).as_ref() == Some(&of) {
        super::browser_pane::focus(state, &setup);
    } else {
        state.show_in(&setup, UiTarget::Wcs);
    }
    let place = CommandKind::SetWcs { pos: [0.0; 3], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 };
    state.pending.push_back(CommandKind::PickedZero { on: (state.document_key(), of), place: Box::new(place) });
}

/// Run a row's fix: an existing command, or the page of the cause.
pub(crate) fn apply(state: &mut State, fix: Fix) {
    match fix {
        Fix::Regenerate(name) => state.generate_operation(&name),
        // #6442: `draw` adds the field request, as it holds the context.
        Fix::ChooseTool(name) | Fix::Open(name) | Fix::Field(name, _) => {
            state.show(UiTarget::Operation(name));
        }
        Fix::ShowMove(name, at) => {
            let spot = camcraft_app::model::find_by_name(&state.world, &name)
                .and_then(|e| camcraft_app::model::with_toolpath(&state.world, &e, |tp| camcraft_app::warned_moves::move_focus(&tp.path.moves, at)))
                .flatten();
            if let Some(p) = spot {
                actions::frame_at(state, [p.x, p.y, p.z]);
            }
            state.reveal_path(&name);
            apply(state, Fix::Open(name));
        }
        Fix::ChooseMachine(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Machine)),
        Fix::ChoosePost(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Post)),
        // #6385: the work zero of the page is the one of the active setup, so the
        // setup becomes active first.
        Fix::SetWorkZero(setup) | Fix::ChooseOffset(setup) => state.show_in(&setup, UiTarget::Wcs),
        Fix::KeepModelOrigin(setup) => keep_model_origin(state, setup),
        Fix::CheckStock(setup) | Fix::ShowStockSource(setup) => state.show_in(&setup, UiTarget::Stock),
        Fix::OnePiece(ask) => one_piece_rows::run(state, *ask),
        Fix::ToolLibrary(_) => state.open_tool_library(),
        Fix::ConfirmGap(name) => state.confirm_fixture_gap(&name),
        Fix::SeatFixture(name) => state.seat_fixture(&name),
        Fix::ConfirmHang(name) | Fix::ConfirmHeld(name) => state.confirm_hang(&name, false),
        Fix::ConfirmSeat(name) => state.confirm_hang(&name, true),
        Fix::ShowFixture(name) | Fix::ShowModel(name) => actions::target(state, UiTarget::Model(name)),
        Fix::ShowRefusal => {
            if let Some(refusal) = state.post_refusal.as_mut() {
                refusal.recall();
            }
        }
        Fix::ShowImportFailure => {
            if let Some(failure) = state.import_failure_mut().as_mut() {
                failure.notice_open = true;
            }
        }
        Fix::SetSeparation(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Post)),
        // The open tab is view state: `draw` opens it, as it holds the context.
        Fix::ShowChecks => {}
        // #6303: the Settings window is the place a pick or Apply retries.
        Fix::OpenSettings => super::settings_window::open(state),
        Fix::Dismiss(id) => state.dismiss_reason(id),
        // #6387: the same page as Open; the geometry is chosen there.
        Fix::Reselect(name) => apply(state, Fix::Open(name)),
    }
}
