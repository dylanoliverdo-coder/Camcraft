//! Shards of a long queued test step (#3431): the step's own test names (`--list`) are split into
//! `<step name> [k/n]` steps that each run their names with `--exact`, so one long binary uses several
//! queue lanes. This file has no I/O; `shard_run` lists the names and checks the logs.
//! Provenance: our own build law (AGENTS.md "Three gate tiers"); libtest's `--list`, `--exact` and
//! `--skip` flags as documented in the rustc book ("Tests"); the 32,767-character command line limit of
//! Windows `CreateProcessW` (Microsoft Learn).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::plan::Step;

/// A queued step is split when its last run took this long or longer (seconds, from `timings.tsv`).
pub const LONG_SECS: u64 = 120;
/// A step gets no more shards than its seconds divided by this: a shard shorter than this gains little.
pub const SHARD_SECS: u64 = 30;
/// The most characters of test names (each with one separator) in one shard. Half of the Windows limit
/// stays free for the executable path and the other args.
pub const MAX_NAME_CHARS: usize = 16_000;
/// `CAMCRAFT_GATE_NO_SHARD=1` runs each step whole, as before #3431.
pub const OPT_OUT: &str = "CAMCRAFT_GATE_NO_SHARD";

pub fn opted_out() -> bool {
    std::env::var_os(OPT_OUT).is_some_and(|v| v == "1")
}

/// The name of shard `k` of `n` (1-based) of the step `base`.
pub fn name(base: &str, k: usize, n: usize) -> String {
    format!("{base} [{k}/{n}]")
}

/// The base step name of a shard name, with `k` and `n`; `None` for a name that is not a shard.
pub fn base_of(name: &str) -> Option<(&str, usize, usize)> {
    let (base, tail) = name.strip_suffix(']')?.rsplit_once(" [")?;
    let (k, n) = tail.split_once('/')?;
    let (k, n) = (k.parse::<usize>().ok()?, n.parse::<usize>().ok()?);
    (!base.is_empty() && k >= 1 && k <= n).then_some((base, k, n))
}

/// The log stem of the base step, from the log stem of one of its shards (`exec::log_name` folds
/// ` [k/n]` to `_k_n_`); `None` for a stem without that tail. `--failed` selects the base step by it.
pub fn base_stem(stem: &str) -> Option<&str> {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let (rest, n) = stem.strip_suffix('_')?.rsplit_once('_')?;
    let (base, k) = rest.rsplit_once('_')?;
    (digits(n) && digits(k) && !base.is_empty()).then_some(base)
}

/// `history` with a row for each base step that has only shard rows: the sum of its shards. A step that
/// was split stays over `LONG_SECS` on the next run, and is split again. A row of the base step itself wins.
pub fn with_sums(mut history: HashMap<String, u64>) -> HashMap<String, u64> {
    let mut sums: BTreeMap<String, u64> = BTreeMap::new();
    for (name, secs) in &history {
        if let Some((base, _, _)) = base_of(name) {
            let sum = sums.entry(base.to_string()).or_insert(0);
            *sum = sum.saturating_add(*secs);
        }
    }
    for (base, sum) in sums {
        history.entry(base).or_insert(sum);
    }
    history
}

/// The count of plan steps that the result rows `names` cover. A row that is not a shard is one step. A
/// split step is one step only when each of its `n` shards has a row: 8 shard rows are never 8 steps.
/// The lane and wave verdicts compare this with the planned step count.
pub fn whole_steps<'a>(names: impl IntoIterator<Item = &'a str>) -> usize {
    let mut whole = 0usize;
    let mut parts: BTreeMap<(&str, usize), BTreeSet<usize>> = BTreeMap::new();
    for name in names {
        match base_of(name) {
            Some((base, k, n)) => drop(parts.entry((base, n)).or_default().insert(k)),
            None => whole = whole.saturating_add(1),
        }
    }
    whole.saturating_add(parts.iter().filter(|((_, n), seen)| seen.len() == *n).count())
}

/// True for a step that can be split: one cargo `test` of one `--lib` or `--test <name>` target, whose
/// libtest args are only `--test-threads=`, `--ignored` and `--skip <name>`. A step with a filter of its
/// own, a known-fail check, a UI step, a build or a site step is never split.
pub fn eligible(s: &Step) -> bool {
    if s.in_ui || s.expect_fail.is_some() || s.site.is_some() || s.args.first().is_none_or(|a| a != "test") {
        return false;
    }
    let Some(split) = s.args.iter().position(|a| a == "--") else { return false };
    let (cargo, libtest) = (&s.args[..split], &s.args[split + 1..]);
    if cargo.iter().any(|a| a == "--no-run") || !cargo.iter().any(|a| a == "--lib" || a == "--test") {
        return false;
    }
    let mut it = libtest.iter();
    while let Some(a) = it.next() {
        let known = a.starts_with("--test-threads=") || a == "--ignored" || (a == "--skip" && it.next().is_some());
        if !known {
            return false;
        }
    }
    true
}

/// The test names of a `--list` output (lines `<name>: test`). `Err` when the output has not exactly one
/// summary line (`N tests, M benchmarks`), a count that differs from it, a benchmark, or a name twice:
/// the caller then runs the step whole.
pub fn parse_list(text: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut summary = Vec::new();
    for l in text.lines() {
        if let Some(n) = l.strip_suffix(": test") {
            names.push(n.to_string());
        } else if let Some(counts) = summary_counts(l) {
            summary.push(counts);
        }
    }
    let &[(tests, benches)] = summary.as_slice() else {
        return Err(format!("`--list` printed {} summary line(s), not one", summary.len()));
    };
    if benches != 0 {
        return Err(format!("`--list` names {benches} benchmark(s)"));
    }
    if tests != names.len() {
        return Err(format!("`--list` names {} test(s), its summary says {tests}", names.len()));
    }
    let unique: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    if unique.len() != names.len() {
        return Err("`--list` names a test twice".into());
    }
    Ok(names)
}

/// `(tests, benchmarks)` of libtest's summary line `N test(s), M benchmark(s)`.
fn summary_counts(line: &str) -> Option<(usize, usize)> {
    let (t, b) = line.split_once(", ")?;
    let count = |s: &str, unit: &str| {
        let (n, word) = s.split_once(' ')?;
        (word == unit || word.strip_suffix('s') == Some(unit)).then(|| n.parse::<usize>().ok())?
    };
    Some((count(t, "test")?, count(b, "benchmark")?))
}

/// The number of shards for a step of `tests` tests that took `secs`, with `lanes` queue lanes: one test
/// in each shard when the tests are few, else no more than the lanes and than `secs / SHARD_SECS` (two or
/// more). Less than 2 means that the step is not split.
pub fn count(tests: usize, lanes: usize, secs: u64) -> usize {
    let by_time = usize::try_from(secs / SHARD_SECS).unwrap_or(usize::MAX).max(2);
    tests.min(lanes).min(by_time)
}

/// The characters that `names` add to a command line: each name and one separator.
pub fn name_chars(names: &[String]) -> usize {
    names.iter().map(|n| n.len().saturating_add(1)).fold(0, usize::saturating_add)
}

/// `names` dealt in turn into `n` shards (the listed order is by name, so the tests of one module spread
/// over the shards). More shards are made while one has more than `max_chars` of names; a single name
/// over the limit stays alone in its shard. No shard is empty.
pub fn partition(names: &[String], n: usize, max_chars: usize) -> Vec<Vec<String>> {
    let mut n = n.clamp(1, names.len().max(1));
    loop {
        let mut shards: Vec<Vec<String>> = vec![Vec::new(); n];
        for (i, name) in names.iter().enumerate() {
            shards[i % n].push(name.clone());
        }
        if n >= names.len() || shards.iter().all(|s| name_chars(s) <= max_chars) {
            shards.retain(|s| !s.is_empty());
            return shards;
        }
        n += 1;
    }
}

/// `Ok` when the shards hold each name of `names` exactly one time and no other name. `Err` names the
/// missing, repeated and unknown tests: a split that loses or repeats a test is never run.
pub fn verify(names: &[String], shards: &[Vec<String>]) -> Result<(), String> {
    let want: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let (mut twice, mut unknown) = (BTreeSet::new(), BTreeSet::new());
    for name in shards.iter().flatten().map(String::as_str) {
        if !want.contains(name) {
            unknown.insert(name);
        } else if !seen.insert(name) {
            twice.insert(name);
        }
    }
    let missing: Vec<&str> = want.difference(&seen).copied().collect();
    if missing.is_empty() && twice.is_empty() && unknown.is_empty() && want.len() == names.len() {
        return Ok(());
    }
    let list = |s: Vec<&str>| s.join(", ");
    Err(format!(
        "the shards do not cover the `--list` names exactly: missing [{}], repeated [{}], unknown [{}]",
        list(missing),
        list(twice.into_iter().collect()),
        list(unknown.into_iter().collect())
    ))
}

/// The shard steps of `step` for its listed `names`: `<step name> [k/n]`, the step's own args and then
/// `--exact <names>`. An empty list means "do not split" (fewer than two shards). `Err` when the split
/// does not cover the names exactly (`verify`).
pub fn steps(step: &Step, names: &[String], shards: usize) -> Result<Vec<Step>, String> {
    if shards < 2 || names.len() < 2 {
        return Ok(Vec::new());
    }
    let parts = partition(names, shards, MAX_NAME_CHARS);
    verify(names, &parts)?;
    let n = parts.len();
    if n < 2 {
        return Ok(Vec::new());
    }
    Ok(parts
        .into_iter()
        .enumerate()
        .map(|(i, part)| {
            let mut s = step.clone();
            s.name = name(&step.name, i + 1, n);
            s.args.push("--exact".into());
            s.args.extend(part);
            s
        })
        .collect())
}

/// The test names of a shard step: its args after `--exact`. Empty for a step that is not a shard.
pub fn names_of(step: &Step) -> &[String] {
    if base_of(&step.name).is_none() {
        return &[];
    }
    let at = step.args.iter().position(|a| a == "--exact").map_or(step.args.len(), |i| i + 1);
    &step.args[at..]
}

/// `args` as the gate prints them. The names after `--exact` of a shard can be 16 KB: the line shows the
/// first one and the count of the others. The step log has a result line for each name.
pub fn shown(args: &[String]) -> String {
    let Some(at) = args.iter().position(|a| a == "--exact") else { return args.join(" ") };
    let (names, flags): (Vec<&String>, Vec<&String>) = args[at + 1..].iter().partition(|a| !a.starts_with("--"));
    if names.len() < 3 {
        return args.join(" ");
    }
    let mut out: Vec<String> = args[..=at].to_vec();
    out.push(names[0].clone());
    out.push(format!("(+{} test names)", names.len() - 1));
    out.extend(flags.into_iter().cloned());
    out.join(" ")
}

/// The names of the shard `step` that have no result line (`test <name> ... `) in its log `text`. A green
/// shard with a name here did not run that test (a name that libtest did not match): the caller makes
/// the shard red.
pub fn unrun(step: &Step, text: &str) -> Vec<String> {
    let mut ran: BTreeSet<&str> = BTreeSet::new();
    for l in text.lines() {
        let Some(rest) = l.strip_prefix("test ") else { continue };
        let name = rest.split_once(" ... ").map(|x| x.0).unwrap_or("");
        ran.insert(name.strip_suffix(" - should panic").unwrap_or(name));
    }
    names_of(step).iter().filter(|n| !ran.contains(n.as_str())).cloned().collect()
}
