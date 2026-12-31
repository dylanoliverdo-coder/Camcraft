//! The whole picture of a pull request, for `cargo xtask review-brief` (#9750): what the issue asks for, the
//! purpose of each changed file, the decisions and the area cards. At most 40 lines of the page.
//! The cards come from the checkout that runs the tool; everything else is a quotation.
//! Provenance: part B of the comment on issue #9750; our own code.

use std::collections::BTreeSet;

use regex::Regex;

use crate::review_brief::cards::{Card, card_lines};
use crate::review_brief::items::{FileDiff, test_file};
use crate::review_brief::page::{Section, code, cut, list, none, plain, quote};

/// Lines of this part without its heading and the blank line before it.
const LINES: usize = 38;
const PROMISE: usize = 10;
/// Issues that the line of the ones that nobody read names.
const NAMED: usize = 20;
/// The area cards leave this number of lines to the purposes, and more when the cards are short.
const PURPOSE: usize = 6;
const DECISIONS: usize = 5;

/// An issue that the PR names.
#[derive(Debug, Clone, Default)]
pub struct Issue {
    pub number: u32,
    pub title: String,
    pub body: String,
    /// The number of its comments, which the brief does not read; `None` when GitHub did not say it.
    pub comments: Option<usize>,
}

impl Issue {
    fn title(&self) -> String {
        let comments = match self.comments {
            Some(0) => String::new(),
            Some(n) => format!(" - {n} comments, NOT READ"),
            None => " - number of comments not known".to_string(),
        };
        quote(&format!("#{} {}", self.number, self.title)) + &comments
    }
}

/// What the brief did not read of the PR and its issues, in words.
pub fn not_read(issues: &Result<Vec<Issue>, String>, rest: &[u32], unread: &[String]) -> Vec<String> {
    let mut out = unread.to_vec();
    if !rest.is_empty() {
        out.push(format!("{} linked issues", rest.len()));
    }
    if let Err(e) = issues {
        out.push(format!("the linked issues ({e})"));
    }
    out
}

const ASKS: &[&str] = &["expected", "done means", "what should happen", "what the user expects", "acceptance", "wanted"];

fn asks(heading: &str) -> bool {
    let h = heading.to_lowercase();
    ASKS.iter().any(|a| h.starts_with(a))
}

/// The heading that a line is, without its marks: `## Done means`, a line that starts bold, or a plain `Done means:`.
fn heading(line: &str) -> Option<(String, String)> {
    let t = line.trim();
    if let Some((h, rest)) = t.split_once(':').filter(|(h, _)| asks(h) && h.len() < 40) {
        return Some((h.to_string(), rest.trim().to_string()));
    }
    if let Some(h) = t.strip_prefix('#') {
        return Some((h.trim_start_matches('#').trim().to_string(), String::new()));
    }
    let (h, rest) = t.strip_prefix("**")?.split_once("**")?;
    let rest = rest.trim_start_matches([':', '.', ' ']);
    Some((h.trim_end_matches([':', '.']).to_string(), rest.to_string()))
}

/// The lines of an issue below "Expected", "Done means" and their like; empty when it has no such part.
pub fn promise(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut on = false;
    // A heading with no text of its own stands on the line of the text below it.
    let mut title = String::new();
    for line in body.lines() {
        if let Some((h, rest)) = heading(line) {
            on = asks(&h);
            title = if on { format!("{h}: ") } else { String::new() };
            if on && !rest.is_empty() {
                out.push(std::mem::take(&mut title) + &rest);
            }
        } else if line.starts_with("Agent:") {
            on = false;
        } else if on && !line.trim().is_empty() {
            out.push(std::mem::take(&mut title) + line.trim());
        }
    }
    out
}

/// The lines for the promise of the issues; `rest` are the linked issues that the brief did not read, `unread` is
/// what GitHub did not give of the PR.
pub fn promises(issues: &Result<Vec<Issue>, String>, rest: &[u32], unread: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    // These lines stand first: a cut of the lines below cannot take them.
    if !unread.is_empty() {
        out.push(format!("Not read of this PR, so an issue can be missing here: {}", unread.join(", ")));
    }
    if !rest.is_empty() {
        let names: Vec<String> = rest.iter().map(|n| format!("#{n}")).collect();
        out.push(format!("Not read: {} more linked issues, read them yourself: {}", rest.len(), list(&names, NAMED)));
    }
    let issues = match issues {
        Ok(i) if i.is_empty() => {
            out.push(none("Promise", "not known. The PR names no issue.", unread));
            return out;
        }
        Ok(i) => i,
        Err(e) => {
            out.push(format!("Promise: not known. {}", plain(e)));
            return out;
        }
    };
    // Each issue gets its share of the lines, so the second one does not fall off.
    let share = PROMISE.saturating_sub(out.len()) / issues.len();
    for i in issues {
        if share < 2 {
            out.push(format!("{} - its text is not shown: read it", i.title()));
            continue;
        }
        let mut lines = vec![i.title()];
        let asks = promise(&i.body);
        if asks.is_empty() {
            lines[0] += " - no part \"Expected\" or \"Done means\" found, so from its start:";
            lines.extend(i.body.lines().filter(|l| !l.trim().is_empty()).map(quote));
        } else {
            lines.extend(asks.iter().map(|l| quote(l)));
        }
        out.extend(cut(&lines, share));
    }
    out
}

/// The first paragraph of the `//!` comment of a source text.
pub fn purpose(text: &str) -> Option<String> {
    let doc: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("//!") && (l.trim().is_empty() || l.starts_with("//") || l.starts_with("#!")))
        .map_while(|l| l.strip_prefix("//!"))
        .map(str::trim)
        .take_while(|l| !l.is_empty())
        .collect();
    (!doc.is_empty()).then(|| doc.join(" "))
}

/// One line for each changed source file that is no test.
pub fn purposes(files: &[FileDiff], text: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let source = |f: &&FileDiff| f.path.ends_with(".rs") && !test_file(&f.path) && !f.deleted && !f.only_moved();
    let mut out = Vec::new();
    let (mut without, mut failed) = (0, 0);
    for f in files.iter().filter(source) {
        match text(&f.path).as_deref().map(purpose) {
            Some(Some(p)) => out.push(quote(&format!("{} - {p}", code(&f.path)))),
            Some(None) => without += 1,
            None => failed += 1,
        }
    }
    if failed > 0 {
        out.push(format!("Purpose not known: git could not show {failed} source files."));
    }
    if without > 0 {
        out.push(format!("Purpose not known: {without} source files have no `//!` comment."));
    }
    out
}

/// The decisions that the diff changes or that `texts` (the PR and its issues) name, with their titles at the head.
pub fn decisions(files: &[FileDiff], texts: &[&str], text: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut paths: BTreeSet<String> = files.iter().map(|f| &f.path).filter(|p| p.starts_with("docs/decisions/") && p.ends_with(".md")).cloned().collect();
    if let Ok(re) = Regex::new(r"docs/decisions/[A-Za-z0-9._-]+\.md") {
        paths.extend(texts.iter().flat_map(|t| re.find_iter(t)).map(|m| m.as_str().to_string()));
    }
    paths
        .iter()
        .map(|p| {
            let title = text(p).and_then(|t| t.lines().find(|l| l.starts_with('#')).map(|l| l.trim_start_matches('#').trim().to_string()));
            quote(&format!("{} - {}", code(p), title.unwrap_or_else(|| "title not known".into())))
        })
        .collect()
}

/// The part "The whole picture". `missing` is what nobody read of the PR and its issues.
pub fn section(promise: &[String], purpose: &[String], decisions: &[String], missing: &[String], files: &[FileDiff], cards: &Result<Vec<Card>, String>) -> Section {
    let mut s = Section::new("The whole picture", LINES, 0);
    let titled = |title: &str, lines: &[String], room: usize| -> Vec<String> {
        if lines.is_empty() {
            return Vec::new();
        }
        let mut v = vec![title.to_string()];
        v.extend(cut(lines, room));
        v
    };
    let more = if missing.is_empty() { String::new() } else { format!(" (there can be more, NOT READ: {})", plain(&list(missing, 6))) };
    let mut rest = titled(&format!("Decisions that the diff, the PR or the issue names{more}:"), decisions, DECISIONS - 1);
    if rest.is_empty() {
        rest.push(none("Decisions", "the diff, the text of the PR and the text of its issues name no file of `docs/decisions/`.", missing));
    }
    let promise = cut(promise, PROMISE);
    let used = promise.len() + rest.len();
    let few = purpose.len().min(PURPOSE - 1) + usize::from(!purpose.is_empty());
    let card = match cards {
        Ok(c) => card_lines(files, c, LINES - used - few),
        Err(e) => vec![format!("Area cards: not known ({}).", plain(e))],
    };
    // The lines that the cards leave free go to the purposes.
    let purpose = titled("Purpose of the changed `.rs` files that are no tests and are not only moved:", purpose, (LINES - used - card.len()).saturating_sub(1));
    for v in [promise, purpose, rest, card] {
        s.lines.extend(v);
    }
    s
}
