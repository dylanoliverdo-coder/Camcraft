//! The counter of `cargo xtask boundary` (#6886): the production files of the front ends (crates/ui,
//! crates/app/src/mcp, crates/app/src/cli*.rs, crates/app/src/script/), their code without comments,
//! strings and test-only items, and the hits of the five bypass classes in that code.
//! Provenance: our own layering law (docs/process/code.md "Dependencies", "Everything Is a Command")
//! and the command audit #6875 (WP16); the lexer is `braces` (the Rust Reference's lexical structure).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use regex::Regex;

use crate::braces::{self, Lex};

/// One bypass class: its key in the baseline file and what it counts.
pub struct Class {
    pub key: &'static str,
    pub what: &'static str,
}

/// The five classes of #6886, in baseline order.
pub const CLASSES: [Class; 5] = [
    Class { key: "flecs_ecs_lines", what: "lines that name flecs_ecs" },
    Class { key: "deny_list_calls", what: "calls to a world-writing app function of DENY_LIST" },
    Class { key: "history_execute_sites", what: "history.execute( / execute_ephemeral( outside the dispatcher" },
    Class { key: "fs_writes", what: "fs::write( / File::create(" },
    Class { key: "raw_apply_invert", what: ".apply(& / .invert(& outside a commands/ directory" },
];

/// The world-writing app functions that a front end must reach through a command (#6875: the New and
/// Open flows of #6880/#6881 and the preference writes of #6893). A name that is generic alone keeps its
/// module; a definition (`fn name(`) and a method of the caller's own type (`.name(`) are not calls.
pub const DENY_LIST: &[&str] = &[
    r"clear_named",
    r"units\s*::\s*set",
    r"machine\s*::\s*set",
    r"post_source\s*::\s*reset",
    r"table_set",
    r"set_document_work_offset",
    r"theme_set",
    r"color_vision_set",
];

/// The one file that may call the history's `execute` (it is the dispatcher of #6875).
pub const DISPATCHER: &str = "crates/app/src/commands/mod.rs";

/// The scanned trees (a directory ends with `/`) and the top-level `cli*.rs` files of crates/app/src.
pub const TREES: &[&str] = &["crates/ui/src/", "crates/app/src/mcp/", "crates/app/src/script/"];
pub const CLI_DIR: &str = "crates/app/src/";

/// The hits of one file: for each class, the 1-based line of each hit (a line can repeat).
pub type Hits = [Vec<usize>; 5];

/// Compiled patterns of the five classes.
pub struct Patterns {
    test_attr: Regex,
    path_attr: Regex,
    mod_decl: Regex,
    flecs: Regex,
    deny: Regex,
    execute: Regex,
    fs_write: Regex,
    apply: Regex,
}

impl Patterns {
    pub fn new() -> Result<Patterns, String> {
        let re = crate::scan::re;
        let deny = re(&format!(r"(\bfn\s+|\.\s*)?\b(?:{})\s*\(", DENY_LIST.join("|")))?;
        Ok(Patterns {
            test_attr: re(r"#\[\s*(?:test|cfg)\b")?,
            path_attr: re(r#"#\[\s*path\s*=\s*"([^"]+)"\s*\]"#)?,
            mod_decl: re(r"\bmod\s+(\w+)\s*;")?,
            flecs: re(r"\bflecs_ecs\b")?,
            deny,
            execute: re(r"\bhistory\w*\s*(?:\(\s*\))?\s*\.\s*execute\s*\(|\bexecute_ephemeral\s*\(")?,
            fs_write: re(r"\bfs\s*::\s*write\s*\(|\bFile\s*::\s*create\s*\(")?,
            apply: re(r"\.\s*(?:apply|invert)\s*\(\s*&")?,
        })
    }
}

/// A file read for the count: its production code (comments, strings and test-only items blanked, one
/// line for each source line) and the modules it declares (`(name, #[path], cfg(test))`).
pub struct Parsed {
    pub code: String,
    pub mods: Vec<(String, Option<String>, bool)>,
}

/// Lexes `text`, blanks exactly the syntax node under each `#[test]` / `#[cfg(test)]` /
/// `#[cfg(all(.., test, ..))]` (see `node_end`) and records the `mod x;` declarations. A node that cannot
/// be bounded stays counted: the counter over-counts, it never drops production code.
pub fn parse(text: &str, p: &Patterns) -> Parsed {
    let raw: Vec<&str> = text.lines().collect();
    let mut st = Lex::default();
    let mut code = raw.iter().map(|l| braces::code(l, &mut st)).collect::<Vec<_>>().join("\n");
    let mut mods = Vec::new();
    // The `#[path]` of a declaration on lines `from..=k`: on the attribute lines right above it, or there.
    let path_of = |from: usize, k: usize| -> Option<String> {
        let first = (0..from).rev().take_while(|&j| raw[j].trim_start().starts_with("#[")).last().unwrap_or(from);
        raw.get(first..=k.min(raw.len().saturating_sub(1)))?.iter().find_map(|l| p.path_attr.captures(l)).map(|c| c[1].to_string())
    };
    let line_at = |s: &str, at: usize| s.get(..at).map_or(0, |h| h.matches('\n').count());
    let mut at = 0;
    while let Some(start) = p.test_attr.find_at(&code, at).map(|m| m.start()) {
        let Some(attr_end) = close_of(&code, start) else { break };
        let end = if test_only_attr(&code[start..attr_end]) { node_end(&code, attr_end) } else { None };
        let Some(end) = end else {
            at = attr_end;
            continue;
        };
        let span = &code[start..end];
        // A file module only: a `mod x;` inside an inline `mod tests { .. }` is not one of this file.
        if let Some(d) = p.mod_decl.captures(span).filter(|_| !span.contains('{')) {
            mods.push((d[1].to_string(), path_of(line_at(&code, start), line_at(&code, end)), true));
        }
        let blank: String = span.chars().map(|c| if c == '\n' { '\n' } else { ' ' }).collect();
        code.replace_range(start..end, &blank);
        at = start + blank.len();
    }
    for (k, line) in code.lines().enumerate() {
        if let Some(d) = p.mod_decl.captures(line) {
            mods.push((d[1].to_string(), path_of(k, k), false));
        }
    }
    Parsed { code, mods }
}

/// The offset after the `]` that closes the attribute starting at `start` (`#[`).
fn close_of(code: &str, start: usize) -> Option<usize> {
    let mut depth = 0i64;
    for (off, c) in code.get(start..)?.char_indices() {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return (c == ']').then_some(start + off + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// The attribute makes its node test-only: `#[test]`, `#[cfg(test)]` or `#[cfg(all(.., test, ..))]`
/// with `test` as a direct argument of `all`. `not`, `any` and each other form are production.
fn test_only_attr(attr: &str) -> bool {
    let a: String = attr.chars().filter(|c| !c.is_whitespace()).collect();
    if a == "#[test]" {
        return true;
    }
    let Some(inner) = a.strip_prefix("#[cfg(").and_then(|r| r.strip_suffix(")]")) else { return false };
    if inner == "test" {
        return true;
    }
    let Some(args) = inner.strip_prefix("all(").and_then(|r| r.strip_suffix(')')) else { return false };
    let mut depth = 0i64;
    let mut parts = vec![String::new()];
    for c in args.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts.iter().any(|x| x == "test")
}

/// Keywords that start an item (after attributes and a visibility): its node ends at a `;` or at the
/// closing brace of its body, and a `,` (generics, `where` clauses) does not end it.
const ITEM_WORDS: &[&str] =
    &["fn", "struct", "enum", "union", "impl", "mod", "use", "const", "static", "trait", "type", "extern", "unsafe", "async", "macro_rules"];

/// The node right after an attribute (from `from`) starts with an item keyword.
fn starts_item(code: &str, from: usize) -> bool {
    let mut rest = code.get(from..).unwrap_or("").trim_start();
    loop {
        if rest.starts_with("#[") {
            let Some(e) = close_of(rest, 0) else { return false };
            rest = rest[e..].trim_start();
        } else if let Some(r) = rest.strip_prefix("pub").filter(|r| !r.starts_with(|c: char| c == '_' || c.is_alphanumeric())) {
            rest = r.trim_start();
            if rest.starts_with('(') {
                let Some(e) = close_of(rest, 0) else { return false };
                rest = rest[e..].trim_start();
            }
        } else {
            break;
        }
    }
    let word: String = rest.chars().take_while(|c| *c == '_' || c.is_alphanumeric()).collect();
    ITEM_WORDS.contains(&word.as_str())
}

/// The end (exclusive offset) of the node after a test-only attribute that ends at `from`. Brackets of
/// all three kinds nest. The node ends at, whichever comes first:
/// - a `;` at depth 0 (kept in the node);
/// - the `}` that closes a `{` opened at depth 0 (a body, a block, a struct-like variant);
/// - a closing bracket below depth 0, the parent's (the node ends before it: a last field, variant,
///   arm or argument without a comma);
/// - for a node that is not an item (a field, variant, match arm, statement or argument), a `,` at
///   depth 0 (kept). A `,` inside `<..>` or between closure parameters ends such a node early, so the
///   rest of it counts: an over-count, never a drop.
///
/// `None` when the text ends first: the caller then keeps the code counted.
fn node_end(code: &str, from: usize) -> Option<usize> {
    let item = starts_item(code, from);
    let mut depth = 0i64;
    for (off, c) in code.get(from..)?.char_indices() {
        let at = from + off;
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => {
                depth -= 1;
                if depth < 0 {
                    return Some(at);
                }
                if depth == 0 && c == '}' {
                    return Some(at + 1);
                }
            }
            ';' if depth == 0 => return Some(at + 1),
            ',' if depth == 0 && !item => return Some(at + 1),
            _ => {}
        }
    }
    None
}

/// The hits of the five classes in the production code of the file `rel` (`/`-separated).
pub fn count(rel: &str, code: &str, p: &Patterns) -> Hits {
    let line_of = |at: usize| code.get(..at).map_or(0, |s| s.matches('\n').count()) + 1;
    let all = |r: &Regex| -> Vec<usize> { r.find_iter(code).map(|m| line_of(m.start())).collect() };
    let mut flecs = all(&p.flecs);
    flecs.dedup();
    let deny = p.deny.captures_iter(code).filter(|c| c.get(1).is_none()).filter_map(|c| c.get(0)).map(|m| line_of(m.start())).collect();
    let execute = if rel == DISPATCHER { Vec::new() } else { all(&p.execute) };
    let in_commands = rel.split('/').any(|c| c == "commands");
    let apply = if in_commands { Vec::new() } else { all(&p.apply) };
    [flecs, deny, execute, all(&p.fs_write), apply]
}

/// `rel` as a `/` path relative to `root`.
pub fn rel_of(root: &Path, f: &Path) -> String {
    let r = f.strip_prefix(root).unwrap_or(f);
    r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// The files of the scanned trees and the top-level `cli*.rs` files, relative to `root`. A scope that is
/// missing, unreadable or without a `.rs` file is an error that names it (#6982 review): an empty scan
/// would count 0 and pass the ratchet silently.
pub fn candidates(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = Vec::new();
    for t in TREES {
        let before = out.len();
        rs_walk(&root.join(t), true, &mut out).map_err(|e| format!("boundary: scope {t}: {e}"))?;
        if out.len() == before {
            return Err(format!("boundary: scope {t} has no .rs file: the scan would count 0"));
        }
    }
    let mut top = Vec::new();
    rs_walk(&root.join(CLI_DIR), false, &mut top).map_err(|e| format!("boundary: scope {CLI_DIR}cli*.rs: {e}"))?;
    let before = out.len();
    out.extend(top.into_iter().filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("cli"))));
    if out.len() == before {
        return Err(format!("boundary: scope {CLI_DIR}cli*.rs has no file: the scan would count 0"));
    }
    Ok(out)
}

/// The `.rs` files in `dir` (with its subdirectories when `deep`); each read error is returned, never
/// skipped, so a scan is never partial.
fn rs_walk(dir: &Path, deep: bool, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("cannot read directory {}: {e}", dir.display()))?;
    let mut paths = Vec::new();
    for entry in rd {
        paths.push(entry.map_err(|e| format!("cannot read an entry of {}: {e}", dir.display()))?.path());
    }
    paths.sort();
    for p in paths {
        let meta = std::fs::metadata(&p).map_err(|e| format!("cannot stat {}: {e}", p.display()))?;
        if meta.is_dir() && deep {
            rs_walk(&p, deep, out)?;
        } else if meta.is_file() && p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
    Ok(())
}

/// A file that is test-only by its name: `tests.rs`, `*_tests.rs` or a file under a `tests/` directory.
pub fn test_by_name(rel: &str) -> bool {
    let mut parts = rel.split('/').collect::<Vec<_>>();
    let name = parts.pop().unwrap_or("");
    name == "tests.rs" || name.ends_with("_tests.rs") || parts.contains(&"tests")
}

/// The file of module `name` declared in `file` (the Rust Reference, "Modules": a `mod.rs`/`lib.rs`/
/// `main.rs` owns its directory, any other `x.rs` owns `x/`; a `#[path]` is relative to the file's dir).
pub fn module_file(file: &Path, name: &str, path: Option<&str>) -> Vec<PathBuf> {
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    if let Some(p) = path {
        return vec![normal(&dir.join(p))];
    }
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let own = if ["mod", "lib", "main"].contains(&stem.as_str()) { dir } else { dir.join(stem) };
    vec![own.join(format!("{name}.rs")), own.join(name).join("mod.rs")]
}

fn normal(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The test-only files among `files`: by name, as the target of a `#[cfg(test)] mod x;`, as any module
/// that a test-only file declares, and each file under the directory that a test-only `x.rs` owns.
/// The name test applies to the path relative to `root` only: a checkout under a `tests/` directory is
/// not test code.
pub fn test_only(root: &Path, files: &BTreeMap<PathBuf, Parsed>) -> BTreeSet<PathBuf> {
    let mut out: BTreeSet<PathBuf> = files.keys().filter(|f| test_by_name(&rel_of(root, f))).cloned().collect();
    loop {
        let before = out.len();
        for (f, parsed) in files {
            let whole = out.contains(f);
            for (name, path, cfg) in &parsed.mods {
                if *cfg || whole {
                    out.extend(module_file(f, name, path.as_deref()).into_iter().filter(|t| files.contains_key(t)));
                }
            }
        }
        let dirs: Vec<PathBuf> = out.iter().filter_map(|f| owned_dir(f)).collect();
        out.extend(files.keys().filter(|f| dirs.iter().any(|d| f.starts_with(d))).cloned());
        if out.len() == before {
            return out;
        }
    }
}

/// The directory that the module file `f` owns (`x.rs` owns `x/`, `mod.rs` owns its own directory).
fn owned_dir(f: &Path) -> Option<PathBuf> {
    let stem = f.file_stem()?.to_string_lossy().into_owned();
    let dir = f.parent()?;
    Some(if stem == "mod" { dir.to_path_buf() } else { dir.join(stem) })
}
