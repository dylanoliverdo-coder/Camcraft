//! The area cards for `cargo xtask review-brief` (#9750): which card a changed file gets, and which lines of a card
//! the page has room for. The cards come from the checkout that runs the tool, never from the head of the PR.
//! Provenance: the match rule of `.claude/skills/review-prs/references/areas/README.md`; our own code.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

use crate::review_brief::items::FileDiff;
use crate::review_brief::page::{code, cut, plain};

pub const CARDS: &str = ".claude/skills/review-prs/references/areas";
/// The page prints at most this number of cards and names the others.
const SHOWN: usize = 3;

/// An area card: its globs, each with its number of characters that are not `*`, and its text without the title and
/// the "Paths" part.
#[derive(Debug, Clone)]
pub struct Card {
    pub name: String,
    globs: Vec<(usize, Regex)>,
    lines: Vec<String>,
}

/// `crates/post/**` as a pattern: `**` crosses folders, `*` does not.
fn glob(g: &str) -> Option<(usize, Regex)> {
    let body = regex::escape(g).replace(r"\*\*/", "(?:.*/)?").replace(r"\*\*", ".*").replace(r"\*", "[^/]*");
    Some((g.chars().filter(|c| *c != '*').count(), Regex::new(&format!("^{body}$")).ok()?))
}

/// The card of a text. The globs stand in backticks from `**Paths:**` to the next line that starts with `**`.
pub fn card(name: &str, text: &str) -> Card {
    let mut c = Card { name: name.to_string(), globs: Vec::new(), lines: Vec::new() };
    let mut in_paths = false;
    for line in text.lines() {
        if line.starts_with("**") {
            in_paths = line.starts_with("**Paths:**");
        }
        if in_paths {
            c.globs.extend(line.split('`').skip(1).step_by(2).filter_map(glob));
        } else if !line.trim().is_empty() && !line.starts_with('#') {
            c.lines.push(line.to_string());
        }
    }
    c
}

/// The cards of the checkout at `root`, sorted by name. `README.md` is no card. One that nobody can read is an error:
/// without it the page would say that an area has no card.
pub fn cards(root: &Path) -> Result<Vec<Card>, String> {
    let bad = |e: std::io::Error| format!("{CARDS}: {e}");
    let mut out: Vec<Card> = Vec::new();
    for e in std::fs::read_dir(root.join(CARDS)).map_err(bad)? {
        let p = e.map_err(bad)?.path();
        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if p.extension().is_some_and(|x| x == "md") && name != "README" {
            out.push(card(&name, &std::fs::read_to_string(&p).map_err(bad)?));
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// The cards of one path: the glob with the most characters that are not `*` wins; two cards can have it.
fn of_path<'a>(cards: &'a [Card], path: &str) -> Vec<&'a Card> {
    let best = |c: &Card| c.globs.iter().filter(|(_, r)| r.is_match(path)).map(|(n, _)| *n).max();
    let top = cards.iter().filter_map(best).max();
    cards.iter().filter(|c| top.is_some() && best(c) == top).collect()
}

/// The lines of a card that fit in `room`: the promise first, then the faults that came back, then the others. They
/// stay in the order of the card.
fn pick(c: &Card, room: usize) -> Vec<String> {
    let mut rank = 2;
    let ranks: Vec<u8> = c
        .lines
        .iter()
        .map(|l| {
            if l.starts_with("**Promise") {
                rank = 0;
            } else if l.starts_with("- ") {
                rank = 1;
            } else if l.starts_with("**") {
                rank = 2;
            }
            rank
        })
        .collect();
    let mut order: Vec<usize> = (0..c.lines.len()).collect();
    order.sort_by_key(|&i| ranks[i]);
    order.truncate(room);
    order.sort_unstable();
    order.iter().map(|&i| c.lines[i].clone()).collect()
}

/// The cards of the areas of the diff in `room` lines, and a line for the source files that no card has.
pub fn card_lines(files: &[FileDiff], cards: &[Card], room: usize) -> Vec<String> {
    // By card name: changed lines and files.
    let mut areas: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut bare: BTreeSet<String> = BTreeSet::new();
    for f in files {
        let of = of_path(cards, &f.path);
        if of.is_empty() && ["crates/", "assets/", "xtask/"].iter().any(|p| f.path.starts_with(p)) {
            bare.insert(code(&f.path.split('/').take(2).collect::<Vec<_>>().join("/")));
        }
        let lines: usize = f.hunks.iter().map(|h| h.old.1 + h.new.1).sum();
        for c in of {
            let a = areas.entry(&c.name).or_default();
            *a = (a.0 + lines, a.1 + 1);
        }
    }
    let mut mine: Vec<(&Card, (usize, usize))> = cards.iter().filter_map(|c| Some((c, *areas.get(c.name.as_str())?))).collect();
    mine.sort_by_key(|x| std::cmp::Reverse(x.1));
    let mut out = Vec::new();
    if !bare.is_empty() {
        out.push(format!("Area card: no card for this area: {}", bare.into_iter().collect::<Vec<_>>().join(", ")));
    }
    if mine.len() > SHOWN {
        let others: Vec<String> = mine.split_off(SHOWN).iter().map(|(c, n)| format!("{} ({} lines)", plain(&c.name), n.0)).collect();
        out.push(format!("More areas in the diff, read their cards in {}: {}", code(CARDS), others.join(", ")));
    }
    let each = room.saturating_sub(out.len()) / mine.len().max(1);
    for (c, (lines, n)) in mine {
        let shown = pick(c, each.saturating_sub(1));
        let rest = match c.lines.len() - shown.len() {
            0 => String::new(),
            more => format!(" - {more} more lines of this card are left out: read the file"),
        };
        out.push(format!("Area card **{}** ({n} files, {lines} changed lines), {}{rest}", plain(&c.name), code(&format!("{CARDS}/{}.md", c.name))));
        out.extend(shown);
    }
    cut(&out, room)
}
