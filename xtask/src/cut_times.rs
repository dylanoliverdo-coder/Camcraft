//! `cargo xtask cut-times` (#5347): one record file for the time of each step of a cut, a
//! Markdown table for the release PR body, and a report of the slowest steps when the cut passes
//! three hours. The file is gitignored (`/gate-logs`), so it never enters the tree that a cut
//! tags. This module has the file I/O; `parse`, `spans`, `table` and `report` are pure.
//! Provenance: issue #5347 and the maintainer's word on it; RFC 3339 timestamps (ISO 8601) and
//! the civil-from-days arithmetic of H. Hinnant's public "chrono-Compatible Low-Level Date
//! Algorithms".

use std::path::{Path, PathBuf};

/// The record file when `--file` is not given. `/gate-logs` is gitignored, so the record never
/// enters the tree that a cut tags.
pub const FILE: &str = "gate-logs/cut-times.tsv";

/// A cut over this many seconds gets a report of its slowest steps (#5347).
pub const THRESHOLD: u64 = 3 * 60 * 60;

/// A record line: the step started or ended at an epoch second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Start,
    End,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Start => "start",
            Kind::End => "end",
        }
    }
}

/// One line of the record file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub kind: Kind,
    pub step: String,
    pub at: u64,
}

/// A closed step: its start and its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub step: String,
    pub start: u64,
    pub end: u64,
}

impl Span {
    pub fn secs(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
}

/// A step name is one line and one field of the record file.
fn check_step(step: &str) -> Result<(), String> {
    if step.is_empty() {
        return Err("cut-times needs a step name, for example \"cut list\"".into());
    }
    if step.contains('\t') || step.contains('\n') || step.contains('\r') || step.contains('|') {
        return Err(format!("a step name is one line and has no tab or pipe, got '{step}'"));
    }
    Ok(())
}

/// The record file's lines. A bad line is refused with its number, never skipped.
pub fn parse(text: &str) -> Result<Vec<Event>, String> {
    let mut events = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let raw = raw.trim_end_matches('\r');
        if raw.trim().is_empty() {
            continue;
        }
        let mut fields = raw.split('\t');
        let (kind, step, at) = match (fields.next(), fields.next(), fields.next(), fields.next()) {
            (Some(k), Some(s), Some(t), None) => (k, s, t),
            _ => return Err(format!("record line {} is not `start|end<TAB>step<TAB>seconds`: {raw}", i + 1)),
        };
        let kind = match kind {
            "start" => Kind::Start,
            "end" => Kind::End,
            other => return Err(format!("record line {}: '{other}' is not start or end", i + 1)),
        };
        check_step(step).map_err(|e| format!("record line {}: {e}", i + 1))?;
        let at: u64 = at
            .parse()
            .map_err(|_| format!("record line {}: '{at}' is not a whole number of seconds", i + 1))?;
        events.push(Event { kind, step: step.to_string(), at });
    }
    Ok(events)
}

/// The record file's text for one more line.
pub fn line(kind: Kind, step: &str, at: u64) -> String {
    format!("{}\t{step}\t{at}\n", kind.name())
}

/// The closed spans in start order, and the steps that have no end yet (a cut in progress).
///
/// # Errors
/// A step that starts twice, or an end without a start, is refused by name.
pub fn spans(events: &[Event]) -> Result<(Vec<Span>, Vec<String>), String> {
    let mut open: Vec<(String, u64)> = Vec::new();
    let mut closed = Vec::new();
    for e in events {
        match e.kind {
            Kind::Start => {
                if open.iter().any(|(s, _)| *s == e.step) {
                    return Err(format!("step '{}' started twice", e.step));
                }
                open.push((e.step.clone(), e.at));
            }
            Kind::End => match open.iter().position(|(s, _)| *s == e.step) {
                Some(i) => {
                    let (step, start) = open.remove(i);
                    if e.at < start {
                        return Err(format!("step '{step}' ended before it started ({} < {start})", e.at));
                    }
                    closed.push(Span { step, start, end: e.at });
                }
                None => return Err(format!("step '{}' ended without a start", e.step)),
            },
        }
    }
    Ok((closed, open.into_iter().map(|(s, _)| s).collect()))
}

/// A duration in a short form: `2h 10m`, `25m 3s`, `42s`. Hours drop the minutes when they are 0.
pub fn fmt_duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 && m > 0 {
        format!("{h}h {m}m")
    } else if h > 0 {
        format!("{h}h")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

/// `3h`, `30m` or `45s` as seconds. Anything else is refused.
pub fn parse_duration(text: &str) -> Result<u64, String> {
    let t = text.trim();
    let bad = || format!("'{text}' is not a duration: use 45s, 30m or 3h");
    let (n, mul) = if let Some(v) = t.strip_suffix('h') {
        (v, 3600)
    } else if let Some(v) = t.strip_suffix('m') {
        (v, 60)
    } else if let Some(v) = t.strip_suffix('s') {
        (v, 1)
    } else {
        return Err(bad());
    };
    let n: u64 = n.parse().map_err(|_| bad())?;
    n.checked_mul(mul).ok_or_else(bad)
}

/// An epoch second as `YYYY-MM-DDTHH:MM:SSZ` (RFC 3339, UTC).
pub fn stamp(epoch: u64) -> String {
    let days = (epoch / 86_400) as i64;
    let rest = epoch % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// The civil date of `days` since 1970-01-01 (Hinnant's civil-from-days).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The Markdown table for the release PR body: one row for each step, then the total.
pub fn table(closed: &[Span], open: &[String]) -> String {
    let mut out = String::from("| Step | Start (UTC) | End (UTC) | Duration |\n|---|---|---|---|\n");
    for s in closed {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            s.step,
            stamp(s.start),
            stamp(s.end),
            fmt_duration(s.secs())
        ));
    }
    for step in open {
        out.push_str(&format!("| {step} | | open | - |\n"));
    }
    let wall = total(closed);
    let sum = step_sum(closed);
    let open_note = if open.is_empty() { "" } else { " (steps still open)" };
    out.push_str(&format!("| **Total** | | | **{}{open_note}** |\n", fmt_duration(wall)));
    if sum != wall {
        out.push_str(&format!("| **Step sum** | | | **{}** |\n", fmt_duration(sum)));
    }
    out
}

/// The wall time of the closed steps: last end minus first start.
pub fn total(closed: &[Span]) -> u64 {
    let (Some(first), Some(last)) = (
        closed.iter().map(|s| s.start).min(),
        closed.iter().map(|s| s.end).max(),
    ) else {
        return 0;
    };
    last.saturating_sub(first)
}

/// The sum of each closed step's duration.
pub fn step_sum(closed: &[Span]) -> u64 {
    closed.iter().fold(0, |sum, s| sum.saturating_add(s.secs()))
}

/// The report under the table: over `threshold`, the slowest steps are named.
pub fn report(closed: &[Span], open: &[String], threshold: u64) -> String {
    let total = total(closed);
    let mut out = format!(
        "Total {} against the {} limit.",
        fmt_duration(total),
        fmt_duration(threshold)
    );
    if total <= threshold {
        if open.is_empty() {
            out.push_str(" The cut is under the limit.\n");
        } else {
            out.push_str(&format!(
                " The cut is under the limit so far (open: {}).\n",
                open.join(", ")
            ));
        }
        return out;
    }
    out.push_str(" The cut is over the limit. The slowest steps:\n");
    let mut rows: Vec<&Span> = closed.iter().collect();
    rows.sort_by(|a, b| b.secs().cmp(&a.secs()).then_with(|| a.step.cmp(&b.step)));
    for s in rows {
        out.push_str(&format!("- {}: {}\n", s.step, fmt_duration(s.secs())));
    }
    out
}

/// The record file's events; a missing file is an empty record.
fn read(path: &Path) -> Result<Vec<Event>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}

/// Appends one line, and creates the log directory when it is missing.
fn append(path: &Path, kind: Kind, step: &str, at: u64) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("open {}: {e}", path.display()))?;
    file.write_all(line(kind, step, at).as_bytes())
        .map_err(|e| format!("write {}: {e}", path.display()))
}

fn now() -> Result<u64, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| "the system clock is before 1970-01-01".to_string())
}

/// `cargo xtask cut-times [--file PATH] [--threshold 3h] start|end <step> | table | report`.
///
/// # Errors
/// A bad argument, a bad record line, a step that starts twice or ends without a start, and an
/// I/O error are refused by name.
pub fn run(root: &Path, args: &[String]) -> Result<i32, String> {
    let (mut file, mut threshold, mut rest) = (None::<PathBuf>, THRESHOLD, Vec::new());
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--file" => {
                let v = args.get(i + 1).ok_or("--file needs a path")?;
                file = Some(PathBuf::from(v));
                i += 2;
            }
            "--threshold" => {
                let v = args.get(i + 1).ok_or("--threshold needs a value like 3h")?;
                threshold = parse_duration(v)?;
                i += 2;
            }
            a if a.starts_with('-') => return Err(format!("cut-times: unknown option '{a}'")),
            _ => {
                rest.push(args[i].clone());
                i += 1;
            }
        }
    }
    let path = match file {
        Some(p) if p.is_absolute() => p,
        Some(p) => root.join(p),
        None => root.join(FILE),
    };
    let cmd = rest
        .first()
        .map(String::as_str)
        .ok_or("cut-times needs a command: start, end, table or report")?;
    let step = rest[1..].join(" ");
    match cmd {
        "start" | "end" => {
            let step = step.trim();
            check_step(step)?;
            let kind = if cmd == "start" { Kind::Start } else { Kind::End };
            let at = now()?;
            let mut events = read(&path)?;
            events.push(Event { kind, step: step.to_string(), at });
            spans(&events)?;
            append(&path, kind, step, at)?;
            println!("{cmd} '{step}' at {}", stamp(at));
            Ok(0)
        }
        "table" | "report" => {
            if !step.is_empty() {
                return Err(format!("cut-times {cmd}: unexpected argument '{step}'"));
            }
            let events = read(&path)?;
            if events.is_empty() {
                return Err(format!(
                    "no record at {}: run `cargo xtask cut-times start <step>` first",
                    path.display()
                ));
            }
            let (closed, open) = spans(&events)?;
            print!("{}", table(&closed, &open));
            if cmd == "report" {
                print!("\n{}", report(&closed, &open, threshold));
            }
            Ok(0)
        }
        other => Err(format!("cut-times: '{other}' is not start, end, table or report")),
    }
}
