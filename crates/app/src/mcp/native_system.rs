//! The system prompt of a Native chat turn (#3425). A Native turn sent the
//! tool list and no instructions, so a local model guessed entity names and
//! parameter shapes and spent its tool rounds on refusals. The prompt is
//! the shared MCP rules, the rules of the chat, and one short context of
//! the open document (units, model, operation, tool and profile names),
//! under a size cap because it rides on every request.
//!
//! Provenance: our own text over this repo's MCP tools and `get_job` shape;
//! no vendor material consulted.

use serde_json::{json, Value};

/// The most characters of the Native system prompt.
pub const NATIVE_SYSTEM_CAP: usize = 4_000;

/// The most names of one kind that the document context lists.
const NAMES_PER_LIST: usize = 20;

/// The rules of the chat, after the shared MCP rules.
pub const CHAT_RULES: &str = "\
Rules of this chat:
- add_operation and edit_operation take one flat \"params\" object: only the fields that list_operation_types lists for the kind. Never wrap them in the kind name.
- \"source\" is a string: \"stock\", or a model or profile name from the document context below. Use the names exactly as they are written there.
- To change an operation, use edit_operation. Do not delete it and add it again.
- Ask the user before you delete anything.
- When the request is done, answer in a few sentences.";

/// The most characters of one name in the document context. A longer
/// name ends in `...`, so one name cannot fill the prompt.
const NAME_CHARS: usize = 40;

/// The document lists, in the order of the line: (key, label, with kind).
const LISTS: [(&str, &str, bool); 4] =
    [("models", "models", false), ("profiles", "profiles", false), ("tools", "tools", false), ("operations", "operations", true)];

/// `name` shortened to [`NAME_CHARS`] characters.
fn short(name: &str) -> String {
    if name.chars().count() > NAME_CHARS {
        format!("{}...", head(name, NAME_CHARS.saturating_sub(3)))
    } else {
        name.to_owned()
    }
}

/// `label: a, b, c` for the first `keep` names in `rows[key]` (by `name`),
/// then `and N more (see get_job)` for the rest, or `None` when there is
/// no name.
fn names(job: &Value, (key, label, kind): (&str, &str, bool), keep: usize) -> Option<String> {
    let rows = job[key].as_array()?;
    let all: Vec<String> = rows
        .iter()
        .filter_map(|r| {
            let name = short(r["name"].as_str()?);
            Some(match r["kind"].as_str().filter(|_| kind) {
                Some(k) => format!("{name} ({})", short(k)),
                None => name,
            })
        })
        .collect();
    if all.is_empty() {
        return None;
    }
    let shown = all.len().min(keep);
    let mut parts = all[..shown].to_vec();
    if all.len() > shown {
        parts.push(format!("and {} more (see get_job)", all.len() - shown));
    }
    Some(format!("{label}: {}", parts.join(", ")))
}

/// The document line with at most `keep[i]` names of list `i`.
fn line_with(job: &Value, keep: [usize; 4]) -> String {
    let mut parts = vec![format!("units {}", short(job["units"].as_str().unwrap_or("mm")))];
    for (list, n) in LISTS.into_iter().zip(keep) {
        parts.extend(names(job, list, n));
    }
    if parts.len() == 1 {
        parts.push("no models, tools or operations yet".to_owned());
    }
    format!("Document: {}.", parts.join("; "))
}

/// One short context of the open document, from a `get_job` reply: at
/// most [`NAMES_PER_LIST`] names of each kind.
#[must_use]
pub fn document_line(job: &Value) -> String {
    line_with(job, [NAMES_PER_LIST; 4])
}

/// The document line in at most `budget` characters. Whole names drop
/// from the end (the last list first) until the line fits; each dropped
/// name counts in its list's `and N more` mark, so the line never ends
/// in a cut name. `None` when even the line without names does not fit.
fn document_line_within(job: &Value, budget: usize) -> Option<String> {
    let mut keep = [NAMES_PER_LIST; 4];
    loop {
        let line = line_with(job, keep);
        if line.chars().count() <= budget {
            return Some(line);
        }
        let last = keep.iter().rposition(|&n| n > 0)?;
        keep[last] -= 1;
    }
}

/// The longest start of `text` of at most `max` characters.
fn head(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

/// The system prompt of a Native turn, at most [`NATIVE_SYSTEM_CAP`]
/// characters: the shared rules, the chat rules, the document line. The
/// line gives up names to fit; it is left out only when the rules alone
/// fill the cap.
#[must_use]
pub fn native_system(job: &Value) -> String {
    let rules = format!("{}\n\n{CHAT_RULES}", super::catalog::RULES);
    let budget = NATIVE_SYSTEM_CAP.saturating_sub(rules.chars().count() + 2);
    match document_line_within(job, budget) {
        Some(line) => format!("{rules}\n\n{line}"),
        None => head(&rules, NATIVE_SYSTEM_CAP).to_owned(),
    }
}

/// The Native payload: the provider's tools and the system prompt.
#[must_use]
pub fn native_context(job: &Value, tools: Vec<Value>) -> Value {
    json!({ "tools": tools, "system": native_system(job) })
}
