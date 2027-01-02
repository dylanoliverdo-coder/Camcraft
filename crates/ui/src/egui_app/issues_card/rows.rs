//! The rows of the Issues card (#5503, revD slice 10): one row for each
//! open issue of the document, each with its level, its cause in one
//! sentence and one fix. The operation rows read the one derived operation
//! state (#5488, `OperationState`), the same source as the Browser rows,
//! the Browser pill and the Properties band, so no two surfaces disagree.
//! A row only reports: the post gate decides alone, and a row that says
//! "failed" stays until the gate passes.
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::Arc;

use camcraft_app::{model, program_entry, setup, setup_mount};

use super::causes::{Group, STEPDOWN_FIELD, TOOL_FIELD};
pub(crate) use super::counts::Counts;
use super::op_rows::operation_row;

use crate::operation_state::Word;
use crate::state::State;

/// How much a row asks of the user, in the order the card lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// The post refuses, or the tool law blocks the operation.
    Failed,
    /// The toolpath is older than its inputs.
    Stale,
    /// Current, with warnings to read before the post.
    Review,
    /// Information: a check that cannot run, an entry note.
    Note,
}

impl Level {
    /// The word of a row that is not about the state of an operation: the
    /// level never shows as a colour alone.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Level::Failed => Word::Failed.text(),
            Level::Stale => Word::Stale.text(),
            Level::Review => Word::Review.text(),
            Level::Note => "Note",
        }
    }
}

/// The one fix of a row: an existing command or the page that fixes the
/// cause. The card adds no command of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fix {
    /// Generate the operation again (`CommandKind::GenerateOperation`).
    Regenerate(String),
    /// Open the operation's page, where its Tool row is.
    ChooseTool(String),
    /// Open the operation's page: no field of it is known as the cause.
    Open(String),
    /// #6442: open the operation at the field that fixes the cause (no value
    /// written): the operation and the field's key (`refusal_field`).
    Field(String, &'static str),
    /// Show the move of the operation that has the finding.
    ShowMove(String, usize),
    /// Open the setup's Machine page (`""`: the implicit setup).
    ChooseMachine(String),
    /// Open the setup's Post page (`""`: the implicit setup, #6132).
    ChoosePost(String),
    /// #6385: open the setup's WCS page, where its work offset is picked.
    ChooseOffset(String),
    /// Open the "Post refused" details notice.
    ShowRefusal,
    /// The tool library window, where the cause is (#6300): the site's key.
    ToolLibrary(String),
    /// Select the fixture, whose page says how its steel is judged.
    ShowFixture(String),
    /// #5955: open the "Import failed" notice again.
    ShowImportFailure,
    /// Open the setup's Post page, where the separation cut length is (#6384).
    SetSeparation(String),
    /// #6238: open the Checks tab, where the stock-sim verdict is.
    ShowChecks,
    /// #6300: open the model page, where its alignment pick is.
    ShowModel(String),
    /// #6303: open the Settings window, where a pick or Apply retries the
    /// preferences write.
    OpenSettings,
    /// Remove one reason's row from Issues.
    Dismiss(crate::status_reasons::ReasonId),
    /// #6387: the geometry of the operation is gone: open it, to choose it again.
    Reselect(String),
    ShowStockSource(String), // #6300: open the setup's stock, where its source is set
    /// #8305: seat the fixture at the stock again; or the part hangs in it at this height. #8329: the gap under a fixture is right.
    SeatFixture(String), ConfirmHang(String), ConfirmHeld(String), ConfirmSeat(String), ConfirmGap(String), CheckStock(String), // CheckStock: open the stock that is only proposed
    SetWorkZero(String), KeepModelOrigin(String), OnePiece(Box<super::one_piece_rows::Ask>), // open the work zero that nobody placed; place it at the model origin; #9632: an answer to a piece with two materials
}

impl Fix {
    /// The button's words.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Fix::Regenerate(_) => "Regenerate",
            Fix::ChooseTool(_) => "Choose tool",
            Fix::Open(_) => "Open operation",
            Fix::Field(_, key) => field_label(key),
            Fix::ShowMove(..) => "Show move",
            Fix::ChooseMachine(_) => "Choose machine",
            Fix::ChoosePost(_) => "Choose post",
            Fix::ChooseOffset(_) => "Choose offset",
            Fix::ShowRefusal => "Show refusal",
            Fix::ToolLibrary(_) => "Open tool library",
            Fix::ShowFixture(_) => "Show fixture",
            Fix::ShowImportFailure => "Show details",
            Fix::SetSeparation(_) => "Set separation",
            Fix::ShowChecks => "Show checks",
            Fix::ShowModel(_) => "Show model",
            Fix::OpenSettings => "Open settings",
            Fix::Dismiss(_) => "Dismiss",
            Fix::Reselect(_) => "Choose geometry",
            Fix::ShowStockSource(_) => "Show stock source",
            Fix::SeatFixture(_) => "Seat on the stock", Fix::ConfirmHang(_) => "Part hangs here", Fix::ConfirmHeld(_) => "Held by something else", Fix::ConfirmSeat(_) => "I checked the seat", Fix::ConfirmGap(_) => "Gap is right",
            Fix::CheckStock(_) => "Check stock",
            Fix::SetWorkZero(_) => "Set work zero", Fix::KeepModelOrigin(_) => super::setup_refusals::MODEL_ORIGIN_RIGHT, Fix::OnePiece(_) => "One material",
        }
    }
}

/// The words of the button that opens the field `key`.
fn field_label(key: &str) -> &'static str {
    match key {
        TOOL_FIELD => "Choose tool",
        STEPDOWN_FIELD => "Open Stepdown",
        "Side" => "Open Side",
        "Clearance Z" | "Retract Z" | "Top Z" | "Bottom Z" => "Open Heights",
        _ => "Open field",
    }
}

/// The word of a row that waits for a choice of the user.
pub(crate) const WAITS: &str = "Waits for you";

/// What a row says besides its cause (flow design 2.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Say {
    /// The title: the operation and its first cause, one sentence in shop
    /// words. `None`: the cause is the title.
    pub(crate) title: Option<String>,
    /// The state word of the operation the row is about.
    pub(crate) state: Option<Word>,
    /// After the state word: how many moves, what to do.
    pub(crate) facts: String,
    /// The post is refused while this row stands.
    pub(crate) stops: bool,
    /// The row waits for a choice of the user: nothing failed.
    pub(crate) waits: bool,
    /// The row only reports: it stands in the list and does not count.
    pub(crate) quiet: bool,
    /// The findings grouped by cause, listed in the opened row.
    pub(crate) groups: Arc<Vec<Group>>,
}

impl Say {
    /// A row of the post's own refusal.
    pub(crate) fn stops() -> Self {
        Self { stops: true, state: Some(Word::PostRefused), ..Self::default() }
    }

    /// A choice that the user did not make yet, and that the post waits for.
    pub(super) fn waits() -> Self {
        Self { stops: true, waits: true, ..Self::default() }
    }

    pub(super) fn state(word: Word, title: String, facts: String) -> Self {
        let stops = matches!(word, Word::Blocked | Word::PostRefused | Word::Failed | Word::Stale);
        Self { title: Some(title), state: Some(word), facts, stops, waits: false, quiet: false, groups: Arc::default() }
    }
}

/// One open issue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IssueRow {
    pub(crate) level: Level,
    /// The whole reason: the opened row and Copy give it.
    pub(crate) cause: String,
    pub(crate) fix: Fix,
    /// The operation this row is about, when `fix` alone does not name it
    /// (for example a machine misfit routing to `Fix::ChooseMachine`).
    pub(crate) op: Option<String>,
    pub(crate) say: Say,
}

impl IssueRow {
    /// The row's title: the cause sentence first.
    pub(crate) fn title(&self) -> &str {
        self.say.title.as_deref().unwrap_or(&self.cause)
    }

    /// The second line: the state word, then the count and the remedy.
    pub(crate) fn subtitle(&self) -> String {
        let word = if self.say.waits { WAITS } else { self.say.state.map_or(self.level.word(), Word::text) };
        if self.say.facts.is_empty() { word.to_owned() } else { format!("{word} \u{b7} {}", self.say.facts) }
    }

    /// The row's place in the list: what stops the post first, then the
    /// failed actions, the reviews and the notes.
    fn rank(&self) -> u8 {
        match self.level {
            _ if self.say.stops => 0,
            Level::Failed | Level::Stale => 1,
            Level::Review => 2,
            Level::Note => 3 + u8::from(self.say.quiet),
        }
    }

    /// The operation this row is about, when it is one's.
    pub(crate) fn operation(&self) -> Option<&str> {
        self.op.as_deref().or(match &self.fix {
            Fix::Regenerate(n) | Fix::ChooseTool(n) | Fix::Open(n) | Fix::Field(n, _) | Fix::ShowMove(n, _) => Some(n.as_str()),
            Fix::ChooseMachine(_) | Fix::ChoosePost(_) | Fix::ChooseOffset(_)
            | Fix::ShowModel(_)
            | Fix::ShowRefusal
            | Fix::ShowFixture(_) | Fix::ConfirmGap(_) | Fix::SeatFixture(_) | Fix::ConfirmHang(_) | Fix::ConfirmHeld(_) | Fix::ConfirmSeat(_)
            | Fix::ShowImportFailure
            | Fix::ShowChecks
            | Fix::SetSeparation(_)
            | Fix::OpenSettings
            | Fix::Dismiss(_)
            | Fix::ToolLibrary(_)
            | Fix::ShowStockSource(_) | Fix::CheckStock(_) | Fix::SetWorkZero(_) | Fix::KeepModelOrigin(_) | Fix::OnePiece(_)
            // #6387: the row of a lost selection names its operation in `op`.
            | Fix::Reselect(_) => None,
        })
    }

    /// What the row is about, for its fields: the operation, the setup or
    /// the post. `None` for the implicit setup.
    pub(crate) fn subject(&self) -> Option<&str> {
        self.operation().or(match &self.fix {
            Fix::ChooseMachine(s) | Fix::ChoosePost(s) | Fix::ChooseOffset(s) | Fix::ShowStockSource(s) | Fix::CheckStock(s) | Fix::SetWorkZero(s) | Fix::KeepModelOrigin(s) => Some(s.as_str()).filter(|s| !s.is_empty()),
            Fix::OnePiece(ask) => Some(ask.setup()), Fix::ShowRefusal => Some("Post"),
            Fix::ToolLibrary(site) => Some(site.as_str()),
            Fix::ShowFixture(n) | Fix::ShowModel(n) | Fix::ConfirmGap(n) | Fix::SeatFixture(n) | Fix::ConfirmHang(n) | Fix::ConfirmHeld(n) | Fix::ConfirmSeat(n) => Some(n),
            Fix::ShowImportFailure => Some("Import"),
            Fix::SetSeparation(s) => Some(s.as_str()).filter(|s| !s.is_empty()),
            Fix::ShowChecks => Some("Post"),
            Fix::OpenSettings => Some("Preferences"),
            Fix::Dismiss(id) => id.area(),
            Fix::Reselect(n) => Some(n.as_str()),
            Fix::Regenerate(_) | Fix::ChooseTool(_) | Fix::Open(_) | Fix::Field(..) | Fix::ShowMove(..) => None,
        })
    }

    /// A key that stays with the row between frames (its open state).
    pub(crate) fn key(&self) -> String {
        // Dismissible events can share the same cause, so hash the event ID as well.
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if !matches!(self.fix, Fix::OnePiece(_)) { self.cause.hash(&mut h); } // #9632: its buttons stay when the words change under the pointer
        if let Fix::Dismiss(id) = &self.fix {
            id.hash(&mut h);
        }
        format!("{}:{}:{}:{:016x}", self.fix.label(), self.subject().unwrap_or_default(), self.level.word(), h.finish())
    }
}

fn row(level: Level, cause: String, fix: Fix) -> IssueRow {
    IssueRow { level, cause, fix, op: None, say: Say::default() }
}

/// The rows of the setups: a setup without a machine, or a setup whose
/// built-in post differs from its mounted machine's named post (#6132).
fn setup_rows(state: &State, out: &mut Vec<IssueRow>) {
    let w = &state.world;
    let names = setup::names(w);
    let contexts: Vec<Option<&str>> =
        if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    let many = contexts.len() > 1;
    for ctx in contexts {
        let (path, machine) = setup_mount::machine_of(w, ctx);
        if machine.is_none() && path.is_empty() {
            let which = match ctx {
                Some(n) if many => format!(" for {n}"),
                _ => String::new(),
            };
            let cause = format!("No machine{which}: travel and fixture checks did not run. They are not passed.");
            out.push(row(Level::Note, cause, Fix::ChooseMachine(ctx.unwrap_or_default().to_owned())));
            continue;
        }
        let post = setup_mount::post_of(w, ctx);
        if let Some(msg) = camcraft_app::posting::post_mismatch_warning(&machine, Some(&post), "") {
            let cause = match ctx {
                Some(n) if many => format!("{n}: {msg}"),
                _ => msg,
            };
            out.push(row(Level::Note, cause, Fix::ChoosePost(ctx.unwrap_or_default().to_owned())));
        }
    }
}

/// The row of a refused post, while its window stands.
fn refusal_row(state: &State) -> Option<IssueRow> {
    let r = state.post_refusal.as_ref()?;
    // The whole reason, its lines joined: a refusal is never cut to its
    // first line. A closing full stop goes, as the sentence adds its own.
    let shown = r.shown();
    let whole = shown.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    let whole = whole.trim_end_matches('.');
    let since = if r.doc_version == state.doc_version { "" } else { " The document has changed since." };
    let cause = format!("Post refused: {whole}. Nothing was written.{since}");
    Some(IssueRow { say: Say::stops(), ..row(Level::Failed, cause, Fix::ShowRefusal) })
}

/// #5955: the row of a failed import, until an import lands or the
/// document is switched.
fn import_row(state: &State) -> Option<IssueRow> {
    let f = state.import_failure().as_ref()?;
    Some(row(Level::Failed, f.cause(), Fix::ShowImportFailure))
}

/// Every operation is suppressed: the program is empty, and the post refuses
/// it.
fn no_program_row(w: &flecs_ecs::prelude::World) -> Option<IssueRow> {
    let ops: Vec<_> = setup::operation_order(w).into_iter().filter_map(|(n, e)| model::operation_of(w, &e).map(|op| (n, op.suppressed))).collect();
    let (first, _) = ops.first().filter(|_| ops.iter().all(|(_, out)| *out))?;
    let title = "Every operation is suppressed: there is no program to post.".to_owned();
    let say = Say { title: Some(title.clone()), facts: "bring an operation back".to_owned(), ..Say::stops() };
    Some(IssueRow { say, ..row(Level::Failed, title, Fix::Open(first.clone())) })
}

/// Every open issue of the document: what stops the post first, then the
/// failed actions, the reviews and the notes; program order inside each.
pub(crate) fn collect(state: &State) -> Vec<IssueRow> {
    let (w, _frame) = (&state.world, camcraft_app::looked_up::frame());
    let mut out = Vec::new();
    out.extend(refusal_row(state));
    out.extend(import_row(state));
    for (name, e) in program_entry::sequence(w) {
        if model::is_operation(w, &e) && !program_entry::is_entry(w, &e) {
            out.extend(operation_row(state, &name, &e));
        }
    }
    out.extend(no_program_row(w).into_iter().chain(super::op_rows::no_values_rows(state)));
    out.extend(super::suppressed_rows::rows(state));
    // #6185: the cached lines of an operation that is no longer Stale go.
    let live: Vec<String> = out.iter().filter(|r| r.level == Level::Stale).filter_map(|r| r.subject().map(str::to_owned)).collect();
    state.checks_cache.stale_lines.retain(&live);
    state.checks_cache.causes.retain(|name| out.iter().any(|r| r.op.as_deref() == Some(name) && !r.say.groups.is_empty()));
    setup_rows(state, &mut out);
    super::fixture_box_rows::collect(state, &mut out);
    out.extend(super::seat_rows::rows(state).into_iter().chain(super::block_rows::rows(state))); // #8305, #9357
    out.extend(super::gap_rows::rows(state)); // #8329
    super::setup_refusals::collect(state, &mut out);
    super::thread_fit_rows::collect(state, &mut out);
    super::sim_rows::collect(state, &mut out);
    out.extend(super::machine_reasons::rows(state));
    out.extend(super::page_reasons::rows(state));
    out.extend(super::tool_library_reasons::rows(state));
    super::separation_reason::collect(state, &mut out);
    out.extend(super::stock_reasons::rows(state));
    super::stock_corner_row::collect(state, &mut out);
    out.extend(super::prefs_reasons::rows(state)); // #6303: a failed preferences write
    out.extend(super::status_reasons::rows(state)); // #6300 A: failed actions
    rest_pocket_draft_rows(state, &mut out);
    super::apply_reasons::collect(state, &mut out);
    out.extend(crate::egui_app::post_dialog_tabs::post_verdict::issue_row(state, &out)); // #7037: the Post dialog's hold, last
    out.sort_by_key(IssueRow::rank);
    out
}

/// #6846: refusal reasons for the open rest-pocket draft live in the Issues
/// card while the rest-pocket page shows only the `Refused` state word.
fn rest_pocket_draft_rows(state: &State, out: &mut Vec<IssueRow>) {
    if state.op_ui.name.is_empty() {
        return;
    }
    // A draft that mirrors an operation that has changed since is old: it is not what the page would apply.
    let still = state.stored_fields(&state.op_ui.name).is_some_and(|now| state.op_ui.base.as_deref() == Some(&now));
    if !still {
        return;
    }
    let camcraft_app::operation::OpParams::Pocket { strategy, rest: Some(_), links, .. } = &state.op_ui.params else {
        return;
    };
    let op = &state.op_ui.name;
    if *strategy == camcraft_app::machining2d::PocketStrategy::Adaptive {
        out.push(row(Level::Failed, camcraft_app::operation::POCKET_ADAPTIVE_RETIRED.to_owned(), Fix::Open(op.clone())));
    }
    if let Err(err) = camcraft_app::machining2d::rest_strategy(*strategy) {
        let text = match &err {
            camcraft_app::machining2d::GenError::Invalid(s)
            | camcraft_app::machining2d::GenError::Empty(s) => s.clone(),
            camcraft_app::machining2d::GenError::At { msg, .. }
            | camcraft_app::machining2d::GenError::Ghosted { msg, .. } => msg.clone(),
            other => other.to_string(),
        };
        out.push(row(Level::Failed, text, Fix::Open(op.clone())));
    }
    if links.approach.predrilled {
        out.push(row(Level::Failed, camcraft_app::operation::REST_PREDRILLED.to_owned(), Fix::Open(op.clone())));
    }
}
