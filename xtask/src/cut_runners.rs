//! The runner guard of the cut gate (#5153): the gate stage runs one job for each entry of the
//! repository variable `CUT_GATE_RUNNERS`. This module refuses an entry that is not a self-hosted
//! cut or post-merge runner, and a list that is empty or longer than `lane_split::MAX_LANES`, so the
//! looser #3253 rule ("a lane may name camcraft-post-merge") keeps its limit in the workflow itself.
//! Provenance: issue #5153 and the maintainer's word on it (the looser rule with a guard); our own
//! `json` reader; GitHub's public Actions documentation for repository variables.

use crate::json::{self, Json};
use crate::lane_split::MAX_LANES;

/// The only runner label lists that a lane may name: the cut runner and the post-merge runner.
pub const ALLOWED: [&[&str]; 2] = [
    &["self-hosted", "camcraft-cut"],
    &["self-hosted", "camcraft-post-merge"],
];

/// The value that an unset or empty variable means: the cut runner alone, one lane, as before #5153.
pub const DEFAULT: &str = r#"[["self-hosted","camcraft-cut"]]"#;

/// One label list, as `runs-on` receives it; `None` for an empty list or a member that is not a string.
fn labels(entry: &Json) -> Option<Vec<String>> {
    let items = entry.items();
    if items.is_empty() {
        return None;
    }
    items.iter().map(|i| i.str().map(str::to_string)).collect()
}

/// The lanes of a `CUT_GATE_RUNNERS` value, one label string for each, or the reason it is refused.
///
/// # Errors
/// The text is not JSON, the list is empty or longer than `max`, or an entry is not one of `ALLOWED`.
pub fn lanes(text: &str, max: usize) -> Result<Vec<String>, String> {
    let text = if text.trim().is_empty() { DEFAULT } else { text };
    let parsed = json::parse(text).ok_or_else(|| format!("CUT_GATE_RUNNERS is not JSON: {text}"))?;
    let entries = parsed.items();
    if entries.is_empty() {
        return Err("CUT_GATE_RUNNERS is not a non-empty list: name at least one runner".into());
    }
    if entries.len() > max {
        return Err(format!(
            "CUT_GATE_RUNNERS names {} lanes; the most is {max} (lane_split::MAX_LANES)",
            entries.len()
        ));
    }
    let mut out = Vec::with_capacity(entries.len());
    for (i, entry) in entries.iter().enumerate() {
        let got = labels(entry).ok_or_else(|| {
            format!("CUT_GATE_RUNNERS lane {} is not a non-empty list of labels", i + 1)
        })?;
        let allowed = ALLOWED
            .iter()
            .any(|a| a.len() == got.len() && a.iter().zip(&got).all(|(x, y)| *x == y.as_str()));
        if !allowed {
            return Err(format!(
                "CUT_GATE_RUNNERS lane {} is [{}]: only [self-hosted, camcraft-cut] and \
                 [self-hosted, camcraft-post-merge] are allowed (AGENTS.md \"The cut runner\")",
                i + 1,
                got.join(", ")
            ));
        }
        out.push(got.join(", "));
    }
    Ok(out)
}

/// `cargo xtask cut-runners [--max N]`: the variable on stdin, the lanes on stdout, a refusal by name.
///
/// # Errors
/// A bad argument, a read error, or a refused list.
pub fn run(args: &[String]) -> Result<i32, String> {
    let mut max = MAX_LANES;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--max" => {
                let v = args.get(i + 1).ok_or("cut-runners --max needs a number")?;
                max = v
                    .parse()
                    .map_err(|_| format!("cut-runners --max '{v}' is not a number"))?;
                i += 2;
            }
            other => return Err(format!("cut-runners: unknown argument '{other}'")),
        }
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
        .map_err(|e| format!("read stdin: {e}"))?;
    let list = lanes(&text, max)?;
    println!("cut gate: {} lane(s): {}", list.len(), list.join(" | "));
    Ok(0)
}
