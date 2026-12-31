//! The Issues row of one operation: its title, its state word and facts, its
//! fix, and the whole reason (flow design 2.7). The words of a finding come
//! from `causes`, the words of a stale path from `edit_words`.
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::Arc;

use camcraft_app::model;
use camcraft_app::world::Entity;

use super::causes;
use super::rows::{Fix, IssueRow, Level, Say};
use crate::operation_state::{OperationState, Word};
use crate::state::State;

fn op_row(level: Level, op: String, cause: String, fix: Fix, say: Say) -> IssueRow {
    IssueRow { level, cause, fix, op: Some(op), say }
}

/// A generator's refusal as the end of a title: without its generic start,
/// the operation's own name and the full stop.
fn plain<'a>(name: &str, why: &'a str) -> &'a str {
    let own = |why: &'a str| why.strip_prefix(name).and_then(|rest| rest.strip_prefix(": ")).unwrap_or(why);
    let why = own(why.trim());
    let why = why.strip_prefix("invalid machining parameters: ").unwrap_or(why);
    own(why).trim_end_matches('.')
}

/// The row of an operation whose path has findings: the first cause is the
/// title and gives the fix, and each cause is a line of the whole reason.
fn found_row(state: &State, level: Level, word: Word, name: String, e: &Entity, lead: String) -> IssueRow {
    let groups = causes::groups_of(state, &name, e);
    let Some((first, sentence)) = causes::lead(&groups) else {
        let title = format!("{name} {lead}");
        return op_row(level, name.clone(), title.clone(), Fix::Open(name), Say::state(word, title, String::new()));
    };
    let remedy = Some(first.remedy.to_string()).filter(|r| !r.is_empty());
    // What the title does not tell: the other causes that stop the post, and
    // the review notes that hold it too. No second cause comes as a surprise.
    let others = groups.iter().filter(|g| g.stops).count().saturating_sub(1);
    let more = match others {
        0 => None,
        1 => Some("1 more cause".to_owned()),
        n => Some(format!("{n} more causes")),
    };
    let notes = camcraft_app::commands::turn_places::review_notes(&state.world, e); // main: the note of a turned folder too
    let review = (!notes.is_empty()).then(|| "review notes hold the post too".to_owned());
    let facts = first.on_moves().into_iter().chain(remedy).chain(more).chain(review).collect::<Vec<_>>().join(" \u{b7} ");
    let title = format!("{name}: {sentence}.");
    let fix = match first.field.and_then(|key| super::refusal_field::field_of(&state.world, e, key)) {
        Some(key) => Fix::Field(name.clone(), key),
        // A finding that the check wrote once for the whole path has no move
        // of its own: the first cut is not where it happened.
        None if !first.shows_move() => Fix::Open(name.clone()),
        None => Fix::ShowMove(name.clone(), first.first),
    };
    let lines: String = groups.iter().map(|g| format!("\n{}", g.line())).chain(notes.iter().map(|n| format!("\nReview note: {n}"))).collect();
    let say = Say { groups: Arc::clone(&groups), ..Say::state(word, title, facts) };
    let cause = format!("{name} {lead}{lines}");
    op_row(level, name, cause, fix, say)
}

/// The row of one operation with each note of its path in the opened row; an
/// operation that needs nothing gets a row for its notes alone.
pub(super) fn operation_row(state: &State, name: &str, e: &Entity) -> Option<IssueRow> {
    let (look, notes) = crate::path_notes::of(&state.world, e);
    match state_row(state, name, e) {
        Some(row) => {
            // The notes to look at stand in the opened row whatever state the
            // operation reads: a path that the post holds still changed its
            // feed. The ones that the row says already are not said twice.
            let more = look.iter().filter(|l| !row.cause.contains(l.as_str())).chain(notes.iter());
            Some(IssueRow { cause: more.fold(row.cause.clone(), |s, l| format!("{s}\n{l}")), ..row })
        }
        None => super::entry_lines::notes_row(state, e, name, &notes),
    }
}

/// One row for each tool that has no values for the material of the stock, with the
/// operations that it cuts there. The post goes on.
pub(super) fn no_values_rows(state: &State) -> Vec<IssueRow> {
    use camcraft_app::operation::recipe::{Missing, missing};
    let w = &state.world;
    let mut tools: Vec<(Missing, Vec<String>)> = Vec::new();
    for (name, e) in camcraft_app::program_entry::sequence(w) {
        let Some(op) = model::operation_of(w, &e).filter(|op| !op.suppressed) else { continue };
        let Some(tool) = model::find_by_name(w, &op.tool).and_then(|t| model::tool_of(w, &t)) else { continue };
        let Some(missing) = missing(w, &name, &op, &tool) else { continue };
        match tools.iter_mut().find(|(m, _)| m.head == missing.head) {
            Some((_, ops)) => ops.push(name),
            None => tools.push((missing, vec![name])),
        }
    }
    let row = |(missing, ops): (Missing, Vec<String>)| {
        let labels = ops.iter().map(|n| state.op_label(n)).collect::<Vec<_>>().join(", ");
        // The numbers of one operation; those of several are on their pages.
        let title = if ops.len() == 1 { missing.text() } else { format!("{}.", missing.head) };
        let first = ops.first().cloned().unwrap_or_default();
        op_row(Level::Review, first.clone(), format!("{title}\nOperations: {labels}"), Fix::Open(first), Say { title: Some(title), facts: labels, ..Say::default() })
    };
    tools.into_iter().map(row).collect()
}

/// The row of one operation, `None` when it needs nothing. A never
/// generated operation is no issue: generating it is the next step of the
/// work, and the Browser row says "never".
fn state_row(state: &State, name: &str, e: &Entity) -> Option<IssueRow> {
    let w = &state.world;
    let st = OperationState::read(state, e);
    let name = name.to_owned();
    Some(match st.word {
        Word::Blocked => {
            let why = st.blocked.unwrap_or_else(|| "the tool law refuses it".to_owned());
            let fix = if st.misfit {
                let setup = model::operation_of(w, e).and_then(|op| op.setup).unwrap_or_default();
                Fix::ChooseMachine(setup)
            } else {
                Fix::ChooseTool(name.clone())
            };
            let say = Say::state(st.word, format!("{name}: {}.", plain(&name, &why)), String::new());
            op_row(Level::Failed, name.clone(), format!("{name} failed: {why}"), fix, say)
        }
        Word::PostRefused if st.refusing > 0 => {
            let line = st.refusal_line().unwrap_or_default();
            let chip = crate::operation_state::chip_tail(state, e);
            // The first word after the name is a colon in the old text: keep it.
            let mut row = found_row(state, Level::Failed, st.word, name.clone(), e, String::new());
            row.cause = row.cause.replacen(&format!("{name} "), &format!("{name}: the post refuses it - {line}.{chip}"), 1);
            // A refusal with no cause group (the chip load above 2x alone)
            // still names what holds the post in its title.
            // Where only an advisory finding is listed (a pilot hole that is too
            // small) and the chip load is what stops the post, the advisory is
            // not the lead and its button is not the fix.
            let advisory_only = !row.say.groups.iter().any(|g| g.stops);
            if row.say.title.as_deref().is_some_and(|t| t.trim() == name) || advisory_only {
                let words = if line.is_empty() { chip.trim().to_owned() } else { format!("the post refuses it - {line}.{chip}") };
                row.say.title = Some(format!("{name}: {}", words.trim()));
                if advisory_only {
                    row.fix = Fix::Open(name.clone());
                }
            } else if let Some(title) = row.say.title.as_mut()
                && !chip.trim().is_empty()
                && !title.contains(chip.trim())
            {
                // Beside another finding the chip load holds the post too:
                // the closed row names it, not only the opened one.
                title.push_str(&chip);
            }
            row
        }
        // Review notes alone: the page has them, with "Mark reviewed". A path
        // of the V2 planner has no note to mark: it is turned off and
        // generated again.
        Word::PostRefused => {
            let line = st.refusal_line().unwrap_or_default();
            let notes = camcraft_app::commands::turn_places::review_notes(w, e); // main: the note of a turned folder too
            let v2 = notes.is_empty() && camcraft_app::operation::planner_choice::is_v2_path(w, e);
            let (line, remedy) = if v2 {
                ("its path is a debugging V2 path, and the post does not write those".to_owned(), "turn DEBUGGING V2 PATHS off in Settings, then generate it again")
            } else {
                (line, "read it, then mark it reviewed on its page")
            };
            let title = notes.first().map_or_else(|| format!("{name}: {line}."), |n| format!("{name}: {}.", plain(&name, n)));
            let lines: String = notes.iter().map(|n| format!("\n{n}")).collect();
            let say = Say::state(st.word, title, remedy.to_owned());
            let fix = if v2 { Fix::OpenSettings } else { Fix::Open(name.clone()) };
            op_row(Level::Failed, name.clone(), format!("{name}: the post refuses it - {line}.{}{lines}", crate::operation_state::chip_tail(state, e)), fix, say)
        }
        // #4480: a refused generation stands as a failure of the operation,
        // with the generator's own reason. The same inputs fail again, so
        // the fix is the field or the page, never "Regenerate" (`fix_of`).
        Word::Failed => {
            let why = st.failure.unwrap_or_else(|| "its generation was refused".to_owned());
            let fix = super::refusal_field::fix_of(w, e, name.clone(), st.failure_field.as_deref(), st.failure_ahead);
            let say = Say::state(st.word, format!("{name}: {}.", plain(&name, &why)), String::new());
            op_row(Level::Failed, name.clone(), format!("{name} failed: {why}"), fix, say)
        }
        Word::Stale => {
            let words = super::stale_reason_cache::words_of(state, e, &name);
            let count = st.warning_count_text();
            let tail = if count.is_empty() { String::new() } else { format!(" \u{b7} {count}") };
            let facts = format!("{} moves cached, not current{tail}", st.moves);
            // #6185: the band is the word alone; the warning lines and the
            // struck-fixture lines that it showed follow the cause here.
            let stamp = model::operation_of(w, e).and_then(|o| o.stamp);
            let lines = super::stale_lines::lines_of(state, &name, stamp, st.warnings, st.moves);
            let more: String = lines.iter().map(|l| format!("\n{l}")).collect();
            // #6387: the lead sentence and the fix come from the edit state.
            let (lead, fix) = super::edit_words::lead_and_fix(&name, &words);
            let say = Say::state(st.word, super::edit_words::title(&name, &words), facts.clone());
            op_row(Level::Stale, name, format!("{lead} The old path shows as not current ({facts}).{more}{}", crate::operation_state::chip_tail(state, e)), fix, say)
        }
        // #5942, #7072: the path is correct but leaves material uncut; the line names what and where.
        Word::Incomplete => {
            let line = st.incomplete_detail().unwrap_or_default();
            let short = line.strip_prefix("Incomplete: ").unwrap_or(&line);
            let say = Say::state(st.word, format!("{name}: {}.", short.trim_end_matches('.')), "see the path notes".to_owned());
            op_row(Level::Review, name.clone(), format!("{name}: {line}. See the path notes.{}", crate::operation_state::chip_tail(state, e)), Fix::Open(name), say)
        }
        Word::Review if st.warnings > 0 => {
            let lead = format!("has {} to review.{}", st.warning_count_text(), crate::operation_state::chip_tail(state, e));
            let mut row = found_row(state, Level::Review, st.word, name, e, lead);
            // #8033: the entry notes follow the warnings, one line each.
            let (lines, _) = crate::path_notes::of(w, e);
            row.cause = lines.iter().fold(row.cause, |s, l| format!("{s}\n{l}"));
            row
        }
        Word::Review => super::entry_lines::review_row(state, e, name, &st),
        // Out of the program: its path holds no post, so it is no failure of
        // the document. A refused run is still told, once, as a note.
        Word::Suppressed if st.path == Word::Failed => {
            let why = st.failure.unwrap_or_else(|| "its generation was refused".to_owned());
            let fix = super::refusal_field::fix_of(w, e, name.clone(), st.failure_field.as_deref(), st.failure_ahead);
            let title = format!("{name} is suppressed, and its last generation failed: {why}");
            op_row(Level::Note, name, title.clone(), fix, Say::state(st.word, title, String::new()))
        }
        Word::Never | Word::UpToDate | Word::Suppressed => return None,
    })
}
