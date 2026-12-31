//! The quick tier's limit for a wide match (#3557). A Gate map that names only the module of a changed
//! file, or the rule of #8915, can select hundreds of suites that do not read the change. The PR plan does
//! not run such a group: it prints the group as left, with the count and the reason. The wide plan
//! (`gate quick --wide`) has no limit and runs before each merge: on a train, or on a PR outside a train.
//! Provenance: our own build law (AGENTS.md "Test the change, not everything"); the maintainer's order on
//! #3557.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{Picks, gate_maps, src_modules, suites_naming};
use crate::plan::{Plan, SHARED, SLOW_BINARIES, batch, ps_sorted};
use crate::scan;

/// A match by module name alone that selects more suites than this is a wide match.
pub(crate) const LIMIT: usize = 40;

/// What the plan says of a group that it does not run.
pub(crate) const LEFT: &str = "left to the train and to main";

/// A group of suites that the PR plan does not run on its own reason.
#[derive(Debug, Default)]
pub(super) struct Left {
    /// The rule that selects the group.
    pub rule: String,
    pub suites: BTreeSet<String>,
    /// The group has the whole UI lib suite too.
    pub ui_lib: bool,
}

/// Leaves a group to the wide plan. A binary of `SLOW_BINARIES` in it runs in each case: the gate that
/// follows a merge does not run those.
pub(super) fn leave(p: &mut Picks, left: Left) {
    for k in left.suites.iter().filter(|k| SLOW_BINARIES.contains(&k.as_str())) {
        p.whole.insert(k.clone());
        p.why.entry(k.clone()).or_insert_with(|| format!("{} (a slow binary: main does not run it)", left.rule));
    }
    // Two changed files of one module select the same group: it is one line in the plan.
    if !p.left.iter().any(|l| l.rule == left.rule) {
        p.left.push(left);
    }
}

/// The first changed source file of a crate of [`SHARED`] whose names select no suite: no Gate map names its
/// modules, or it is a crate root, which has no module. Nothing says which suites read it, so it keeps the
/// batch plan, also with `--wide` (review 6531676811 of the pull request for #3557).
pub(super) fn without_suites(root: &Path, changed: &[String]) -> Result<Option<String>, String> {
    if !changed.iter().any(|f| shared_file(f).is_some()) {
        return Ok(None);
    }
    let maps = gate_maps(root)?;
    for f in changed {
        if shared_file(f).is_some() && named_by(root, &maps, f)?.is_empty() {
            return Ok(Some(f.clone()));
        }
    }
    Ok(None)
}

/// The crate of [`SHARED`] that has the file, and the path below the crate.
fn shared_file(f: &str) -> Option<(&'static str, &str)> {
    SHARED.iter().find_map(|d| Some((*d, f.strip_prefix("crates/")?.strip_prefix(d)?.strip_prefix('/')?)))
}

/// The suites that a source file of a shared crate selects by its names.
fn named_by(root: &Path, maps: &[(String, String, String)], f: &str) -> Result<BTreeSet<String>, String> {
    let Some((d, rest)) = shared_file(f) else { return Ok(BTreeSet::new()) };
    let mut suites = BTreeSet::new();
    for (md, m, sub) in src_modules(root, d, rest)? {
        suites.extend(suites_naming(maps, &md, &m, &sub)?.0);
    }
    Ok(suites)
}

/// src modules -> the suites whose Gate map names them (own crate: `::mod` or `{..mod..}`; others:
/// `crate::mod`). A file in a submodule picks the suites naming `mod::sub` or `mod (.. sub ..)` when
/// there are any, else every suite naming the module, up to [`LIMIT`].
pub(super) fn map_modules(root: &Path, p: &mut Picks, notes: &mut Vec<String>) -> Result<(), String> {
    if p.mods.is_empty() {
        return Ok(());
    }
    let maps = gate_maps(root)?;
    for (md, m, sub) in p.mods.clone() {
        let (pick, use_sub) = suites_naming(&maps, &md, &m, &sub)?;
        let shown = if sub.is_empty() { format!("{md}::{m}") } else { format!("{md}::{m}::{sub}") };
        let lbl = if use_sub { shown.clone() } else { format!("{md}::{m}") };
        let limited = !p.wide && !use_sub && pick.len() > LIMIT;
        notes.push(format!(
            "  src {shown} -> {} suite(s) by gate map ({}){}",
            pick.len(),
            if use_sub { "submodule" } else { "module" },
            if limited { format!(", {LEFT}") } else { String::new() }
        ));
        if limited {
            let rule = format!("gate map names {lbl}, more than {LIMIT} suites by the module name alone");
            leave(p, Left { rule, suites: pick.into_iter().collect(), ui_lib: false });
            continue;
        }
        for k in pick {
            p.whole.insert(k.clone());
            p.why.entry(k).or_insert_with(|| format!("gate map names {lbl}"));
        }
    }
    Ok(())
}

/// The changed inputs of a crate's suites select each suite of the crate. `read` has the data files that a
/// suite reads by name (`fixture_inputs`, #2740): their readers have a step already, so the PR plan leaves
/// the other suites when they are more than [`LIMIT`]. A file that no suite names runs each suite, and Rust code does
/// too, also in a fixture folder: a suite can compile it without its name in a string.
pub(super) fn map_inputs(root: &Path, p: &mut Picks, read: &BTreeSet<String>) {
    for (d, rest) in p.inputs.clone() {
        let suites: BTreeSet<String> = scan::binaries(root, &d).into_iter().map(|b| format!("{d}:{b}")).collect();
        let code = rest.to_ascii_lowercase().ends_with(".rs");
        if !p.wide && !code && suites.len() > LIMIT && read.contains(&format!("crates/{d}/{rest}")) {
            // One line for each crate: the suites of the group are the same for each file.
            let rule = format!("a data file below crates/{d}/tests changed, and the suites that name its folder run");
            leave(p, Left { rule, suites, ui_lib: false });
            continue;
        }
        for key in suites {
            p.why.entry(key.clone()).or_insert_with(|| format!("shared test input {rest}"));
            p.whole.insert(key);
        }
    }
}

/// The lines of the groups that the plan leaves, and of a plan with more than [`LIMIT`] whole suites the
/// count for each reason. A suite of a group that a different rule selects runs, and is not counted.
pub(super) fn describe(p: &Picks, notes: &mut Vec<String>) {
    if p.whole.len() > LIMIT {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        for k in &p.whole {
            *by.entry(p.why.get(k).map_or("no reason", String::as_str)).or_default() += 1;
        }
        notes.push(format!("  WIDE PLAN: {} whole suites, by reason:", p.whole.len()));
        notes.extend(by.iter().map(|(why, n)| format!("    {n} - {why}")));
    }
    let mut all: BTreeSet<&String> = BTreeSet::new();
    for l in &p.left {
        let not_run: BTreeSet<&String> = l.suites.iter().filter(|k| !p.whole.contains(*k)).collect();
        let ui = if l.ui_lib && !p.libs.contains("ui") { " and the whole UI lib suite" } else { "" };
        if not_run.is_empty() && ui.is_empty() {
            continue;
        }
        notes.push(format!("  NOT RUN: {} suite(s){ui} {LEFT} - {}", not_run.len(), l.rule));
        all.extend(not_run);
    }
    if !all.is_empty() {
        notes.push(format!("  NOT RUN, together {} suite(s): {}", all.len(), ps_sorted(all.into_iter().cloned()).join(" ")));
        notes.push("  `gate quick --wide` runs them before the merge: on the head of the train, or of a PR outside a train (#3557)".into());
    }
}

/// The step names of the suites that the plan names as left: the wide plan runs them.
pub(super) fn named_as_left(p: &Picks) -> BTreeSet<String> {
    let step = |k: &String| k.replacen(':', " suites: ", 1);
    let ui = p.left.iter().any(|l| l.ui_lib).then(|| "ui suites: lib".to_string());
    p.left.iter().flat_map(|l| l.suites.iter().map(step)).chain(ui).collect()
}

/// What the plan says of the suites that no plan before the merge runs (#9699). It is not `NOT RUN`: that is
/// the word for a group that the wide plan runs, and the rule of the Wide run in `merge.md` reads it.
pub(crate) const AFTER: &str = "ONLY AFTER THE MERGE";

/// A changed source file of a crate of [`SHARED`] selects by Gate map, where it gave the batch plan before. One
/// line has the count of the suites of the batch plan that this plan does not run and does not name as left. The
/// PR plan and the wide plan give the same count. A suite with a step for some of its tests only is in the count.
/// `named` is `None` where no such file changed.
pub(super) fn count_after_merge(root: &Path, plan: &mut Plan, named: Option<&BTreeSet<String>>) {
    let Some(named) = named else { return };
    let all: BTreeSet<String> = batch(root).steps.into_iter().map(|s| s.name).filter(|n| n.contains(" suites: ")).collect();
    let run: BTreeSet<&String> = plan.steps.iter().map(|s| &s.name).collect();
    let rest = all.iter().filter(|n| !run.contains(n) && !named.contains(*n)).count();
    if rest > 0 {
        plan.notes.push(format!(
            "  {AFTER}: {rest} of {} suite(s) do not run as a whole in the PR plan or in the wide plan - a source file of {} selects by Gate map. They run on `main` after the merge (#9699)",
            all.len(),
            SHARED.join(" or ")
        ));
    }
}

#[cfg(test)]
#[path = "quick_wide_tests.rs"]
mod tests;
