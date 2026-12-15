//! The "Rest machining" group on the 2D Pocket page (`Passes` tab, #1815).
//!
//! Provenance: our own UI over the `RestParams` model of
//! `camcraft_app::machining2d`; no vendor material or text consulted.

use std::borrow::Cow;

use egui::Ui;

use camcraft_app::links::Approach;
use camcraft_app::machining2d::{GenError, PocketStrategy, RestParams, RestSource, rest_strategy};
use camcraft_app::operation::rest_op::edit::RestEdit;
use camcraft_app::operation::{POCKET_ADAPTIVE_RETIRED, REST_PREDRILLED};
use camcraft_app::units::Unit;

use super::fields::{combo, num_row};
use super::layout::{consequence, consequence_wide, group, group_body_shown, prop_row_hint};

const REST_GROUP: &str = "Rest machining";

/// The one-line summary of the rest group under its closed header (#6369):
/// the active source, from the group's own values; off says so. With the
/// previous-operations source it is the cached line that names the earlier
/// operations that cut (#6386), read from the generator's own chain.
#[must_use]
pub(super) fn rest_summary<'a>(rest: Option<&RestParams>, u: Unit, sources: Option<&'a str>) -> Cow<'a, str> {
    match rest {
        None => "Off: no rest source".into(),
        Some(r) => match (r.source, sources) {
            (RestSource::PreviousOperations, Some(line)) => Cow::Borrowed(line),
            (RestSource::PreviousOperations, None) => "Rest from previous operations".into(),
            (RestSource::EnteredTool, _) => {
                format!("Rest from entered tool \u{d8} {}", camcraft_app::units::len(r.previous_tool_diameter, u, 3)).into()
            }
        },
    }
}

/// Draws the optional "Rest machining" group inside 2D Pocket's `Passes` tab.
/// Edits ride the page draft and commit via `EditOperationParams` on Apply.
pub(super) fn rest_group(
    ui: &mut Ui,
    u: Unit,
    tool_diameter: Option<f64>,
    strategy: PocketStrategy,
    approach: &Approach,
    rest: &mut Option<RestParams>,
    sources: Option<&str>,
) {
    let mut armed = rest.is_some();
    let g = group(ui, REST_GROUP, Some(&mut armed), |ui| {
        if let Some(r) = rest.as_mut() {
            // #2033: which reading plans the rest area. The previous tool
            // rows are not read from the previous operations, so they hide.
            let mut from = usize::from(r.source == RestSource::PreviousOperations);
            prop_row_hint(
                ui,
                "Rest stock from",
                "entered tool: trusts the previous tool below; previous operations: reads the stock that the earlier operations of this setup leave at every cut depth",
                |ui| combo(ui, "rest_source", &mut from, &["Entered tool", "Previous operations"]),
            );
            r.source = if from == 1 { RestSource::PreviousOperations } else { RestSource::EnteredTool };
            if r.source == RestSource::PreviousOperations {
                consequence(ui, &rest_summary(Some(r), u, sources));
            }
            if r.source == RestSource::EnteredTool {
                prop_row_hint(
                    ui,
                    "Prev. tool Ø",
                    "diameter of the larger tool that previously roughed this pocket; must exceed this tool's diameter",
                    |ui| num_row(ui, u, &mut r.previous_tool_diameter),
                );
                prop_row_hint(
                    ui,
                    "Prev. corner rad.",
                    "corner (bull-nose) radius of that previous tool (0 for a flat end mill)",
                    |ui| num_row(ui, u, &mut r.previous_corner_radius),
                );
                prop_row_hint(
                    ui,
                    "Prev. stock left",
                    "radial stock left on the pocket walls by the previous operation",
                    |ui| num_row(ui, u, &mut r.previous_stock_to_leave),
                );
            }
            prop_row_hint(
                ui,
                "Rest allowance",
                "grows the computed rest area outward so passes overlap the previous tool's cut",
                |ui| num_row(ui, u, &mut r.allowance),
            );
            // A legacy draft carries the global retirement refusal as well as
            // the rest-specific refusal below; Apply reports the former first.
            if strategy == PocketStrategy::Adaptive {
                consequence(ui, POCKET_ADAPTIVE_RETIRED);
            }
            if let Err(err) = rest_strategy(strategy) {
                let text = match &err {
                    GenError::Invalid(s) | GenError::Empty(s) => s.as_str(),
                    GenError::At { msg, .. } | GenError::Ghosted { msg, .. } => msg.as_str(),
                    other => &other.to_string(),
                };
                consequence(ui, text);
            }
            if approach.predrilled {
                consequence(ui, REST_PREDRILLED);
            }
        }
    });
    // #6369: a closed group (off or folded) still says which rest source is
    // active, so the choice is not hidden behind the fold.
    if !group_body_shown(ui, REST_GROUP, armed, true) {
        consequence_wide(ui, &rest_summary(rest.as_ref().filter(|_| armed), u, sources));
    }
    if g.toggled {
        // #5857: the switch is the same group edit as MCP's `rest`: on
        // starts from the defaults, off clears the group.
        let edit = if armed { RestEdit::arm() } else { RestEdit::Off };
        *rest = edit.apply(*rest, tool_diameter);
    }
}
