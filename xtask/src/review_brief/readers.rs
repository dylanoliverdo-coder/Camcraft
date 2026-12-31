//! The places that use a changed function, constant or public field and that the diff does not write, for
//! `cargo xtask review-brief` (#9750): a search for the name as a word in the head commit, joined with the graph.
//! What it cannot know: which of two functions with the same name a call means, and a use that a macro builds.
//! Provenance: `git grep`; the visibility rules of the Rust Reference; our own code.

use std::collections::{HashMap, HashSet};

use crate::review_brief::graph::Edge;
use crate::review_brief::items::{FileDiff, Item, Kind, test_file};
use crate::review_brief::page::{code, list};

/// At most this number of places for each name; the page gives the number of the others.
pub const SHOWN: usize = 10;
/// With more other definitions than this, a place that only the search found says nothing: the page counts it.
const SHARED: usize = 10;

/// A changed item with its file.
#[derive(Debug, Clone)]
pub struct Changed {
    pub path: String,
    pub item: Item,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// How the brief knows a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum How {
    Graph,
    Check,
    NameOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub how: How,
    pub path: String,
    pub line: usize,
    /// The line names the type too: `Tool::new`.
    pub qualified: bool,
}

/// The lines of the head that hold one of `names` as a word, by name. Comments and `use` lines are no use of it.
pub fn search(git: &dyn Fn(&[&str]) -> Result<String, String>, head: &str, names: &HashSet<String>) -> Result<HashMap<String, Vec<Hit>>, String> {
    let mut out: HashMap<String, Vec<Hit>> = HashMap::new();
    if names.is_empty() {
        return Ok(out);
    }
    let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    let any = format!(r"\b(?:{})\b", sorted.join("|"));
    // 234 names in this repository: 0.5 s with PCRE, 36 s with a list of fixed words. A git with no PCRE takes the list.
    let fixed = || {
        let mut args = vec!["grep", "-n", "-I", "-w", "-F", "--full-name"];
        sorted.iter().for_each(|n| args.extend(["-e", n]));
        args.extend([head, "--", "*.rs"]);
        git(&args)
    };
    let text = git(&["grep", "-n", "-I", "-P", "--full-name", "-e", &any, head, "--", "*.rs"]).or_else(|_| fixed())?;
    for l in text.lines() {
        let Some(rest) = l.strip_prefix(head).and_then(|r| r.strip_prefix(':')) else { continue };
        let mut p = rest.splitn(3, ':');
        let (Some(path), Some(line), Some(text)) = (p.next(), p.next().and_then(|n| n.parse().ok()), p.next()) else { continue };
        let t = text.trim_start();
        if t.starts_with("//") {
            continue;
        }
        let import = t.starts_with("use ") || t.starts_with("pub use ");
        let words: HashSet<&str> = text.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
        for w in words {
            // An import is no use of the name, but `use a::depth as d` hides the uses that follow.
            if names.contains(w) && (!import || text.contains(&format!("{w} as "))) {
                let hit = Hit { path: path.to_string(), line, text: text.to_string() };
                out.entry(w.to_string()).or_default().push(hit);
            }
        }
    }
    Ok(out)
}

/// `crates/app` of `crates/app/src/x.rs`; `xtask` of `xtask/src/x.rs`.
fn krate(path: &str) -> &str {
    let n = if path.starts_with("crates/") { 2 } else { 1 };
    path.match_indices('/').nth(n - 1).map_or(path, |(i, _)| &path[..i])
}

/// The word before `name` in a line that defines it (`fn name`, `const name`).
fn defines(text: &str, name: &str) -> bool {
    ["fn", "const", "static", "struct", "enum", "trait", "type"].iter().any(|k| {
        text.match_indices(&format!("{k} {name}")).any(|(i, m)| {
            let word = |c: char| c.is_alphanumeric() || c == '_';
            !text[..i].ends_with(word) && !text[i + m.len()..].starts_with(word)
        })
    })
}

/// The places of `c` outside the diff, the best known first, the number of other definitions of its name, and the
/// lines that have the name of a field in a different form (`let Cut { feed } = c`): they can be a use of it.
pub fn places(c: &Changed, hits: &[Hit], edges: &[Edge], files: &HashMap<&str, &FileDiff>) -> (Vec<Place>, usize, Vec<String>) {
    let name = c.item.name.as_str();
    let mut others = 0;
    let mut odd = Vec::new();
    let mut found: Vec<(Place, u8)> = Vec::new();
    for h in hits {
        let own = h.path == c.path && (c.item.start..=c.item.end).contains(&h.line);
        if defines(&h.text, name) {
            others += usize::from(!own);
            continue;
        }
        let field = c.item.kind == Kind::Field;
        if own
            || files.get(h.path.as_str()).is_some_and(|f| f.writes(h.line))
            || (!c.item.public && krate(&h.path) != krate(&c.path))
        {
            continue;
        }
        if field && !h.text.contains(&format!(".{name}")) && !h.text.contains(&format!("{name}:")) {
            odd.push(code(&format!("{}:{}", h.path, h.line)));
            continue;
        }
        // The nearest first: named with its type, then the same crate, then the source of others, then tests.
        let qualified = c.item.owner.as_ref().is_some_and(|o| h.text.contains(&format!("{o}::{name}")));
        let far = u8::from(krate(&h.path) != krate(&c.path));
        let rank = if test_file(&h.path) { 3 + far } else if qualified { 0 } else { 1 + far };
        found.push((Place { how: How::NameOnly, path: h.path.clone(), line: h.line, qualified }, rank));
    }
    // The graph can be some commits away from the head: an edge takes the nearest line of its file that has the
    // name. An edge with no such line is a call that the head does not have.
    for e in edges {
        let near = found
            .iter_mut()
            .filter(|(p, _)| p.path == e.path && p.how == How::NameOnly)
            .min_by_key(|(p, _)| p.line.abs_diff(e.line));
        if let Some((p, _)) = near {
            p.how = if e.sure { How::Graph } else { How::Check };
        }
    }
    found.sort_by(|a, b| (a.1, a.0.how, &a.0.path, a.0.line).cmp(&(b.1, b.0.how, &b.0.path, b.0.line)));
    (found.into_iter().map(|(p, _)| p).collect(), others, odd)
}

/// `a.rs:3, 9` for two places of one file that stand together.
fn by_file(places: &[&Place]) -> String {
    let mut out: Vec<String> = Vec::new();
    for group in places.chunk_by(|a, b| a.path == b.path) {
        let lines: Vec<String> = group.iter().map(|p| p.line.to_string()).collect();
        out.push(code(&format!("{}:{}", group[0].path, lines.join(", "))));
    }
    out.join(", ")
}

/// The words for the lines with the name of a field in a different form.
pub fn different(odd: &[String]) -> String {
    if odd.is_empty() { String::new() } else { format!("{} lines have the name in a different form, read them: {}", odd.len(), list(odd, 3)) }
}

/// The line of one changed item: its places by the way that the brief knows them, ten at most.
pub fn line(c: &Changed, places: &[Place], others: usize, odd: &[String]) -> String {
    let mut parts = Vec::new();
    let shown: Vec<&Place> = places.iter().filter(|p| others <= SHARED || p.how != How::NameOnly || p.qualified).take(SHOWN).collect();
    for (how, label) in [(How::Graph, "called at"), (How::Check, "check this"), (How::NameOnly, "by name only")] {
        let of: Vec<&Place> = shown.iter().copied().filter(|p| p.how == how).collect();
        if !of.is_empty() {
            parts.push(format!("{label}: {}", by_file(&of)));
        }
    }
    let more = places.len() - shown.len();
    if more > 0 {
        parts.push(format!("{more} more places left out"));
    }
    if !odd.is_empty() {
        parts.push(different(odd));
    }
    let same = if others > 0 { format!(" ({others} other definitions have this name)") } else { String::new() };
    format!("- {}{same} - {}", code(&c.item.title()), parts.join("; "))
}
