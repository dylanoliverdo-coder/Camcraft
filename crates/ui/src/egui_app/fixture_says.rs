//! What the post refuses or asks of the workholding of a setup, on its page: the
//! lines of the Issues card about its fixtures (`seat_rows`, `gap_rows`) under the
//! header of the group, and on each fixture the buttons that answer them. The page has no words and no command of its
//! own here.
//! Provenance: our own page over our own Issues rows.

use egui::Ui;

use camcraft_app::fixture;

use super::issues_card::rows::{Fix, IssueRow, Level};
use super::issues_card::{self, gap_rows, seat_rows};
use super::layout::button;
use crate::state::State;

pub(crate) use super::issues_card::seat_rows::PUT_IN_VISE;
const PUT_HELP: &str = "The vise goes to the stock and its jaws close on it, with its parallels. The part and the work zero stay. One undo step.";

fn rows(state: &State) -> Vec<IssueRow> {
    let mut all = seat_rows::rows(state);
    all.extend(gap_rows::rows(state));
    all
}

/// The questions under a line: the button says them, the line above gives the cause.
fn is_answer(fix: &Fix) -> bool {
    matches!(fix, Fix::ConfirmHang(_) | Fix::ConfirmHeld(_) | Fix::ConfirmSeat(_))
}

/// The causes that stop the post or ask for a look, for the fixtures of `ctx`.
pub(super) fn lines(state: &State, ctx: Option<&str>) -> Vec<String> {
    let holds = fixture::tagged(&state.world, ctx);
    let mine = |r: &IssueRow| match &r.fix {
        // Fixtures that no check could judge: the row names their setup.
        Fix::ShowStockSource(of) => of == ctx.unwrap_or_default(),
        _ => r.subject().is_some_and(|name| holds.iter().any(|(n, _)| n == name)),
    };
    let own = format!("setup '{}': ", ctx.unwrap_or_default());
    let said = rows(state).into_iter().filter(|r| !is_answer(&r.fix) && mine(r));
    // The page is the setup's: its name is not said again.
    said.map(|r| r.cause.strip_prefix(&own).map(str::to_owned).unwrap_or(r.cause)).collect()
}

/// The buttons that answer the lines about fixture `name`.
pub(super) fn answers(ui: &mut Ui, state: &mut State, name: &str) {
    let mine: Vec<IssueRow> = rows(state).into_iter().filter(|r| r.subject() == Some(name) && !matches!(r.fix, Fix::ShowFixture(_))).collect();
    if mine.is_empty() {
        return;
    }
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for r in &mine {
            let label = seat_rows::label(state, &r.fix);
            let help = if label == PUT_IN_VISE { PUT_HELP.to_owned() } else { r.cause.clone() };
            if button(ui, label).on_hover_text(help).clicked() {
                picked = Some(r.fix.clone());
            }
        }
    });
    if let Some(fix) = picked {
        issues_card::apply(state, fix);
    }
}

/// Does a line about `name` hold the post now?
#[must_use]
pub(super) fn held(state: &State, name: &str) -> bool {
    rows(state).iter().any(|r| r.level != Level::Note && r.subject() == Some(name))
}

#[cfg(test)]
#[path = "fixture_says_tests.rs"]
mod tests;
