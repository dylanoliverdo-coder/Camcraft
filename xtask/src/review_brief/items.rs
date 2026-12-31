//! The changed lines of a diff and the Rust items around them, for `cargo xtask review-brief` (#9750). It reads
//! the text line by line with the lexer of the gate (`braces`) and `regex`: xtask has no parser crate.
//! What it cannot see: an item that a macro makes, a second item on the same line, and a header with a `{ N }`
//! const argument (the item then ends too early).
//! Provenance: the Rust Reference's item grammar and the unified diff format of git; our own code.

use std::sync::OnceLock;

use regex::Regex;

use crate::braces::{self, Lex};

/// One hunk of a zero-context diff: 1-based first line and line count at the base and at the head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub old: (usize, usize),
    pub new: (usize, usize),
    /// The `@@ ` line, as the quick plan reads it.
    pub header: String,
}

/// One changed file. `old` is the path at the base (another one after a rename).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub old: String,
    pub added: bool,
    pub deleted: bool,
    pub binary: bool,
    pub hunks: Vec<Hunk>,
    /// The value that a removed and an added line give to `GENERATOR_OUTPUT_VERSION`, only from a line that defines it.
    pub version: [Option<String>; 2],
}

impl FileDiff {
    /// True when the head line `n` is a line that the diff writes.
    pub fn writes(&self, n: usize) -> bool {
        self.hunks.iter().any(|h| (h.new.0..h.new.0 + h.new.1).contains(&n))
    }

    /// A rename with no changed line.
    pub fn only_moved(&self) -> bool {
        !self.added && !self.deleted && !self.binary && self.path != self.old && self.hunks.is_empty()
    }
}

fn re(slot: &'static OnceLock<Option<Regex>>, pat: &str) -> Option<&'static Regex> {
    slot.get_or_init(|| Regex::new(pat).ok()).as_ref()
}

fn hunk(line: &str) -> Option<Hunk> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    let c = re(&RE, r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")?.captures(line)?;
    let n = |i: usize, or: usize| c.get(i).map_or(Some(or), |m| m.as_str().parse().ok());
    Some(Hunk { old: (n(1, 0)?, n(2, 1)?), new: (n(3, 0)?, n(4, 1)?), header: line.to_string() })
}

/// A path of a diff header: git quotes a name with a special character.
fn header_path(s: &str) -> Option<String> {
    let s = s.trim_end_matches('\t').trim_matches('"');
    (s != "/dev/null").then(|| s.strip_prefix("a/").or_else(|| s.strip_prefix("b/")).unwrap_or(s).to_string())
}

/// The value of a diff line that defines `GENERATOR_OUTPUT_VERSION`. A line that only quotes the name gives nothing.
fn version_of(body: &str) -> Option<String> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    let c = re(&RE, r"^[+-]\s*(?:pub(?:\s*\([^)]*\))?\s+)?const GENERATOR_OUTPUT_VERSION\b[^=]*=\s*([^;]*)")?.captures(body)?;
    Some(c[1].trim().to_string())
}

/// The files of `git diff -U0 -M`. A hunk body is skipped by its line counts, so a changed line that looks like
/// a header is never read as one.
pub fn parse_diff(text: &str) -> Vec<FileDiff> {
    let mut out: Vec<FileDiff> = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            // `a/X b/X`: both halves are the same but for a rename, which has its own lines.
            let half = rest.len() / 2;
            let path = rest.get(half + 1..).and_then(header_path).unwrap_or_default();
            out.push(FileDiff { old: path.clone(), path, ..FileDiff::default() });
            continue;
        }
        let Some(f) = out.last_mut() else { continue };
        if let Some(h) = hunk(line) {
            for _ in 0..h.old.1 + h.new.1 {
                let Some(body) = lines.next() else { break };
                if let Some(v) = version_of(body) {
                    f.version[usize::from(body.starts_with('+'))] = Some(v);
                }
            }
            f.hunks.push(h);
        } else if let Some(p) = line.strip_prefix("rename from ") {
            f.old = p.trim_matches('"').to_string();
        } else if let Some(p) = line.strip_prefix("rename to ") {
            f.path = p.trim_matches('"').to_string();
        } else if line.starts_with("new file mode") {
            f.added = true;
        } else if line.starts_with("deleted file mode") {
            f.deleted = true;
        } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
            f.binary = true;
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fn,
    Type,
    Const,
    Field,
    Impl,
    Mod,
}

/// One item of a source text, with its 1-based line span (doc comments and attributes included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    /// The type of the `impl`, the trait or the struct that holds it.
    pub owner: Option<String>,
    /// `pub` with no limit, or a member of a trait or of an `impl Trait for`: other crates can use it.
    pub public: bool,
    pub start: usize,
    pub end: usize,
    parent: Option<usize>,
}

impl Item {
    pub fn title(&self) -> String {
        match &self.owner {
            Some(o) => format!("{o}::{}", self.name),
            None => self.name.clone(),
        }
    }
}

const LEAD: &str = r"^\s*(?:#\[[^\]]*\]\s*)*(?:(pub)(\s*\([^)]*\))?\s+)?";

/// The item that starts on this line of code (strings and comments are blank already).
fn start_of(code: &str) -> Option<(Kind, String, bool)> {
    static FN: OnceLock<Option<Regex>> = OnceLock::new();
    static OTHER: OnceLock<Option<Regex>> = OnceLock::new();
    static IMPL: OnceLock<Option<Regex>> = OnceLock::new();
    let public = |c: &regex::Captures| c.get(1).is_some() && c.get(2).is_none();
    let f = re(&FN, &format!(r"{LEAD}(?:(?:default|const|async|unsafe|extern)\s+)*fn\s+(\w+)"))?;
    if let Some(c) = f.captures(code) {
        return Some((Kind::Fn, c[3].to_string(), public(&c)));
    }
    let o = re(&OTHER, &format!(r"{LEAD}(?:unsafe\s+)?(struct|enum|union|trait|type|const|static|mod|macro_rules!)\s+(?:mut\s+)?(\w+)"))?;
    if let Some(c) = o.captures(code) {
        let kind = match &c[3] {
            "const" | "static" => Kind::Const,
            "mod" => Kind::Mod,
            _ => Kind::Type,
        };
        // `#[macro_export]` stands on a line of its own and a macro has no `pub`: take each one as open to other crates.
        return Some((kind, c[4].to_string(), public(&c) || &c[3] == "macro_rules!"));
    }
    re(&IMPL, r"^\s*(?:unsafe\s+)?impl\b")?.is_match(code).then(|| (Kind::Impl, String::new(), false))
}

/// The type of an `impl` header, and true for `impl Trait for Type`.
fn impl_of(header: &str) -> (String, bool) {
    let text = header.split_once("impl").map_or("", |x| x.1).trim_start();
    let mut depth = 0i32;
    let mut flat = String::new();
    let mut last = ' ';
    for c in text.chars() {
        match c {
            '<' => depth += 1,
            '>' if last != '-' => depth -= 1,
            _ if depth == 0 => flat.push(c),
            _ => {}
        }
        last = c;
    }
    let flat = flat.split(" where ").next().unwrap_or_default();
    let (of_trait, ty) = flat.split_once(" for ").map_or((false, flat), |(_, t)| (true, t));
    let ty = ty.rsplit("::").next().unwrap_or(ty);
    (ty.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect(), of_trait)
}

struct Open {
    item: usize,
    /// Brace depth before the item.
    depth: i64,
    opened: bool,
    header: String,
}

/// The items of a source text, in the order of their first lines. Fields with a `pub` are items too.
pub fn items(text: &str) -> Vec<Item> {
    static FIELD: OnceLock<Option<Regex>> = OnceLock::new();
    let field = re(&FIELD, &format!(r"{LEAD}(\w+)\s*:(?:[^:]|$)"));
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<Item> = Vec::new();
    let mut of_trait: Vec<bool> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let (mut lex, mut depth, mut round) = (Lex::default(), 0i64, 0i64);
    for (i, line) in lines.iter().enumerate() {
        let code = braces::code(line, &mut lex);
        // A header that is still open (`fn f(` over some lines) holds no other item.
        let in_header = open.last().is_some_and(|o| !o.opened);
        let parent = open.last().map(|o| o.item);
        let found = if in_header { None } else { start_of(&code) };
        if let Some((kind, name, public)) = found {
            let mut start = i;
            while start > 0 && lead_line(lines[start - 1]) {
                start -= 1;
            }
            let holder = parent.map(|p| (out[p].kind, out[p].name.clone(), of_trait[p]));
            let owner = holder.as_ref().filter(|h| matches!(h.0, Kind::Impl | Kind::Type)).map(|h| h.1.clone());
            let public = public || holder.is_some_and(|h| h.2);
            out.push(Item { kind, name, owner, public, start: start + 1, end: i + 1, parent });
            of_trait.push(kind == Kind::Type && code.contains("trait "));
            open.push(Open { item: out.len() - 1, depth, opened: false, header: String::new() });
            round = 0;
        } else if let Some(p) = parent.filter(|&p| !in_header && out[p].kind == Kind::Type)
            && open.last().is_some_and(|o| depth == o.depth + 1)
            && let Some(c) = field.and_then(|f| f.captures(&code))
            && c.get(1).is_some()
        {
            let owner = Some(out[p].name.clone());
            out.push(Item { kind: Kind::Field, name: c[3].to_string(), owner, public: c.get(2).is_none(), start: i + 1, end: i + 1, parent });
            of_trait.push(false);
        }
        for ch in code.chars() {
            if let Some(o) = open.last_mut().filter(|o| !o.opened) {
                o.header.push(ch);
            }
            match ch {
                '(' | '[' => round += 1,
                ')' | ']' => round -= 1,
                '{' => {
                    depth += 1;
                    // The `{` of a value (`const X: T = T { .. };`) opens no body: such an item ends at its `;`.
                    if let Some(o) = open.last_mut().filter(|o| !o.opened && out[o.item].kind != Kind::Const) {
                        o.opened = true;
                        if out[o.item].kind == Kind::Impl {
                            let (name, tr) = impl_of(&o.header);
                            out[o.item].name = name;
                            of_trait[o.item] = tr;
                        }
                    }
                }
                '}' => {
                    depth -= 1;
                    if open.last().is_some_and(|o| depth <= o.depth && (o.opened || depth < o.depth)) {
                        close(&mut open, &mut out, i);
                    }
                }
                ';' if round <= 0 && open.last().is_some_and(|o| !o.opened && depth <= o.depth) => {
                    close(&mut open, &mut out, i);
                }
                _ => {}
            }
        }
        if !code.trim().is_empty() && open.last().is_some_and(|o| !o.opened)
            && let Some(o) = open.last_mut()
        {
            o.header.push(' ');
        }
    }
    let last = lines.len();
    open.iter().for_each(|o| out[o.item].end = last);
    out
}

fn close(open: &mut Vec<Open>, out: &mut [Item], line: usize) {
    if let Some(o) = open.pop() {
        out[o.item].end = line + 1;
    }
}

fn lead_line(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("///") || (t.starts_with("#[") && start_of(t).is_none())
}

/// True for a line that changes no code: blank, or a comment.
fn no_code(line: &str) -> bool {
    let t = line.trim();
    t.is_empty() || t.starts_with("//")
}

/// The items that the lines `ranges` (first line, count) change: the outermost function around a line, else the
/// field, the type or the constant. A line of an `impl`, a `mod` or a file with no item around it gives nothing.
pub fn touched(text: &str, items: &[Item], ranges: &[(usize, usize)]) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<usize> = Vec::new();
    for &(first, count) in ranges {
        for n in first..first + count {
            if lines.get(n.wrapping_sub(1)).is_none_or(|l| no_code(l)) {
                continue;
            }
            let Some(mut at) = items.iter().rposition(|t| t.start <= n && n <= t.end) else { continue };
            let mut up = items[at].parent;
            while let Some(p) = up {
                if items[p].kind == Kind::Fn {
                    at = p;
                }
                up = items[p].parent;
            }
            if !matches!(items[at].kind, Kind::Impl | Kind::Mod) && !out.contains(&at) {
                out.push(at);
            }
        }
    }
    out.sort_unstable();
    out
}

/// True when an inline `#[cfg(test)] mod tests` (or `mod x_tests`) holds the item.
pub fn in_test_mod(items: &[Item], at: usize) -> bool {
    let mut up = items[at].parent;
    while let Some(p) = up {
        if items[p].kind == Kind::Mod && (items[p].name == "tests" || items[p].name.ends_with("_tests")) {
            return true;
        }
        up = items[p].parent;
    }
    false
}

/// True for a file that holds tests only, by its path.
pub fn test_file(path: &str) -> bool {
    path.contains("/tests/") || path.ends_with("tests.rs") || path.ends_with("_test.rs")
}
