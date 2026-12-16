//! `cargo xtask boundary` (#6886): the ratchet of the front-end boundary. It counts the five bypass
//! classes of `boundary_counter` in the production files of the front ends, compares them with the
//! checked-in baseline `xtask/boundary-baseline.txt`, fails on a rise and asks to lower the baseline on
//! a fall. The quick gate runs it when a scanned file, the baseline or this counter changed.
//! Provenance: our own layering law (docs/process/code.md "Dependencies", "Everything Is a Command")
//! and the command audit #6875 (WP16).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[path = "boundary_counter.rs"]
pub mod counter;

use crate::exec::Done;
use crate::plan::{Plan, Step};
use counter::{Hits, Parsed, Patterns, CLASSES};

/// The baseline file, relative to the root.
pub const BASELINE: &str = "xtask/boundary-baseline.txt";
/// The gate step name.
pub const NAME: &str = "boundary ratchet";

const USAGE: &str = "usage: cargo xtask boundary [--list] [--lower]
  counts the front-end bypass classes and compares them with xtask/boundary-baseline.txt:
  exit 1 on a rise, exit 0 with a request to lower the baseline on a fall
  --list   print each hit (file:line) of each class
  --lower  write the counts that fell into the baseline (never a rise)";

/// The gate step: the count runs in-process (`not_cargo`), so the running xtask binary is never rebuilt.
pub fn step() -> Step {
    let mut s = Step::new(NAME, &[], "");
    s.internal = true;
    s
}

/// The run of a step that is not a cargo command: the site tests (#4133) or this ratchet; `None` for a
/// cargo step.
pub(crate) fn not_cargo(root: &Path, log_dir: &Path, dry: bool, n: usize, s: &Step) -> Option<Result<Done, String>> {
    if s.internal {
        return Some(execute(root, log_dir, dry, n, s));
    }
    s.site.map(|mode| crate::site_step::execute(root, log_dir, dry, n, s, mode))
}

/// Runs the ratchet as gate step `n`: its lines go to the console and to the step's log; a rise, an
/// unreadable baseline or tree is a FAIL row.
fn execute(root: &Path, log_dir: &Path, dry: bool, n: usize, s: &Step) -> Result<Done, String> {
    let done = |ok: bool, secs: u64, note: String| Done { name: s.name.clone(), ok, stall: false, secs, note, built: None };
    println!("[{n:02}] {}", s.name);
    println!("     (in-process) cargo xtask boundary: the counts against {BASELINE}");
    if dry {
        return Ok(done(true, 0, "dry run".into()));
    }
    let t0 = Instant::now();
    let verdict = std::fs::read_to_string(root.join(BASELINE))
        .map_err(|e| format!("cannot read {BASELINE}: {e}"))
        .and_then(|t| parse_baseline(&t))
        .and_then(|base| measure(root).map(|(now, _)| compare(&now, &base)));
    let (lines, ok, note) = match verdict {
        Ok((lines, code)) => {
            let rose: Vec<&str> = lines.iter().filter(|l| l.contains(" RISE ")).filter_map(|l| l.split_whitespace().next()).collect();
            let note = if rose.is_empty() { "no class rose".to_string() } else { format!("rose: {}", rose.join(", ")) };
            (lines, code == 0, note)
        }
        Err(e) => (vec![e.clone()], false, e),
    };
    let log = log_dir.join(crate::exec::log_name(n, &s.name));
    std::fs::write(&log, lines.join("\n") + "\n").map_err(|e| format!("write {}: {e}", log.display()))?;
    lines.iter().for_each(|l| println!("     {l}"));
    let secs = t0.elapsed().as_secs();
    println!("     {} in {secs}s {note}", crate::exec::row(ok, false));
    Ok(done(ok, secs, note))
}

/// A changed path that can move a count: a scanned file, the baseline or the counter itself.
pub fn touched(changed: &[String]) -> Option<&String> {
    changed.iter().find(|f| {
        let cli = f.strip_prefix(counter::CLI_DIR).is_some_and(|r| r.starts_with("cli") && !r.contains('/'));
        counter::TREES.iter().any(|t| f.starts_with(t))
            || cli
            || f.as_str() == BASELINE
            || f.starts_with("xtask/src/boundary")
    })
}

/// Adds the step to a quick plan when `changed` reaches it.
pub fn add(plan: &mut Plan, changed: &[String]) {
    if let Some(f) = touched(changed) {
        plan.notes.push(format!("boundary ratchet: {f} changed (a scanned file, {BASELINE} or the counter)"));
        plan.steps.push(step());
    }
}

/// The batch fallback of quick with the step: a shared crate or the workspace changed, so it always runs.
pub fn with(mut plan: Plan) -> Plan {
    plan.steps.push(step());
    plan
}

/// The counts of a tree, and the hits of each class by file (`/` path relative to the root).
pub type Measured = ([usize; 5], Vec<(String, Hits)>);

/// The counts of the tree at `root`, and the hits of each class by file.
pub fn measure(root: &Path) -> Result<Measured, String> {
    let p = Patterns::new()?;
    let mut files: BTreeMap<PathBuf, Parsed> = BTreeMap::new();
    for f in counter::candidates(root)? {
        let text = std::fs::read_to_string(&f).map_err(|e| format!("boundary: cannot read {}: {e}", f.display()))?;
        files.insert(f, counter::parse(&text, &p));
    }
    let tests = counter::test_only(root, &files);
    if files.keys().all(|f| tests.contains(f)) {
        return Err("boundary: no production file in the scanned scopes: the scan would count 0".into());
    }
    let mut total = [0usize; 5];
    let mut hits = Vec::new();
    for (f, parsed) in files.iter().filter(|(f, _)| !tests.contains(*f)) {
        let rel = counter::rel_of(root, f);
        let h = counter::count(&rel, &parsed.code, &p);
        for (t, v) in total.iter_mut().zip(&h) {
            *t = t.saturating_add(v.len());
        }
        if h.iter().any(|v| !v.is_empty()) {
            hits.push((rel, h));
        }
    }
    Ok((total, hits))
}

/// Reads a baseline: `<key> <count>` lines, `#` comments and blank lines; each class exactly once.
pub fn parse_baseline(text: &str) -> Result<[usize; 5], String> {
    let mut out: [Option<usize>; 5] = [None; 5];
    for (n, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let bad = || format!("{BASELINE}:{}: expected `<class> <count>`, got {l:?}", n + 1);
        let (key, val) = l.split_once(char::is_whitespace).ok_or_else(bad)?;
        let val: usize = val.trim().parse().map_err(|_| bad())?;
        let i = CLASSES.iter().position(|c| c.key == key).ok_or_else(|| format!("{BASELINE}:{}: unknown class {key:?}", n + 1))?;
        if out[i].replace(val).is_some() {
            return Err(format!("{BASELINE}:{}: class {key} given twice", n + 1));
        }
    }
    let mut got = [0usize; 5];
    for (i, c) in CLASSES.iter().enumerate() {
        got[i] = out[i].ok_or_else(|| format!("{BASELINE}: class {} is missing", c.key))?;
    }
    Ok(got)
}

/// The baseline text for `counts`.
pub fn render_baseline(counts: &[usize; 5]) -> String {
    let mut s = String::from(
        "# The boundary ratchet of `cargo xtask boundary` (#6886): production counts of the front-end bypass\n\
         # classes. A rise fails the quick gate; after a fall, lower the count (`cargo xtask boundary --lower`).\n",
    );
    for (c, n) in CLASSES.iter().zip(counts) {
        s.push_str(&format!("{} {n}\n", c.key));
    }
    s
}

/// The verdict lines and exit code of `now` against `base`: 1 when a class rose, else 0.
pub fn compare(now: &[usize; 5], base: &[usize; 5]) -> (Vec<String>, i32) {
    let mut lines = Vec::new();
    let mut code = 0;
    for ((c, &n), &b) in CLASSES.iter().zip(now).zip(base) {
        let verdict = if n > b {
            code = 1;
            format!("RISE {} -> {n}: FAIL - route the new site through a command, or remove it", b)
        } else if n < b {
            format!("fell {b} -> {n}: lower the baseline (cargo xtask boundary --lower)")
        } else {
            "ok".to_string()
        };
        lines.push(format!("{:<22} {n:>5}  ({}) {verdict}", c.key, c.what));
    }
    (lines, code)
}

pub fn run(root: &Path, args: &[String]) -> Result<i32, String> {
    let (mut list, mut lower) = (false, false);
    for a in args {
        match a.as_str() {
            "--list" => list = true,
            "--lower" => lower = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(0);
            }
            other => return Err(format!("boundary: unknown argument {other:?}\n{USAGE}")),
        }
    }
    let path = root.join(BASELINE);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("boundary: cannot read {BASELINE}: {e}"))?;
    let base = parse_baseline(&text)?;
    let (now, hits) = measure(root)?;
    if list {
        for (i, c) in CLASSES.iter().enumerate() {
            println!("{}:", c.key);
            for (rel, h) in &hits {
                h[i].iter().for_each(|l| println!("  {rel}:{l}"));
            }
        }
    }
    let (lines, code) = compare(&now, &base);
    lines.iter().for_each(|l| println!("{l}"));
    if lower && code == 0 && now != base {
        std::fs::write(&path, render_baseline(&now)).map_err(|e| format!("boundary: cannot write {BASELINE}: {e}"))?;
        println!("lowered {BASELINE}");
    } else if lower && code != 0 {
        println!("not lowered: a class rose");
    }
    Ok(code)
}

#[cfg(test)]
#[path = "boundary_tests.rs"]
mod tests;
