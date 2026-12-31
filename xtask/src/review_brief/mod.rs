//! `cargo xtask review-brief <PR>` (#9750): one page of Markdown with the facts about a pull request, so that its
//! reviewer needs no search. It uses no model and builds nothing. It reads GitHub, git and the source, and it never
//! checks out the head. The page is no evidence and does not replace the diff.
//! Provenance: issue #9750 and its comment on the whole picture; our own review process (`docs/process/review.md`).

mod cards;
mod facts;
mod github;
mod graph;
mod items;
mod page;
mod picture;
mod readers;
#[cfg(test)]
mod known_tests;
#[cfg(test)]
mod syntax_tests;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::merge_plan::short;
use crate::merge_plan_git::{self, git, is_ancestor};
use facts::Code;
use github::{Finding, Gh, Level, Pull};
use graph::Graph;
use page::{Section, code, none, plain, quote, render};

const USAGE: &str = "usage: cargo xtask review-brief <PR> [--head <sha>] [--graph <graph.json>] [--repo owner/name] [--remote origin]
      --head: an earlier head of the PR, not the head that GitHub names now";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub pr: u32,
    pub head: Option<String>,
    pub graph: Option<PathBuf>,
    pub repo: Option<String>,
    pub remote: String,
}

pub fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args { pr: 0, head: None, graph: None, repo: None, remote: "origin".into() };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--head" => {
                let sha = value()?;
                if sha.len() < 7 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(format!("--head needs a commit sha, got '{sha}'"));
                }
                a.head = Some(sha);
            }
            "--graph" => a.graph = Some(value()?.into()),
            "--repo" => a.repo = Some(value()?),
            "--remote" => a.remote = value()?,
            s if s.starts_with('-') || a.pr != 0 => return Err(format!("unknown review-brief argument '{s}'\n{USAGE}")),
            s => a.pr = s.parse().map_err(|_| format!("'{s}' is not a PR number\n{USAGE}"))?,
        }
    }
    if a.pr == 0 { Err(format!("give a PR number\n{USAGE}")) } else { Ok(a) }
}

pub fn run(root: &Path, args: &[String]) -> Result<i32, String> {
    let a = parse(args)?;
    let page = brief(root, &a, &|args| merge_plan_git::gh(root, args));
    for scratch in [scratch_ref(a.pr), base_ref(a.pr)] {
        if git(root, &["rev-parse", "--verify", "--quiet", &scratch]).is_ok()
            && let Err(e) = git(root, &["update-ref", "-d", &scratch])
        {
            eprintln!("warning: could not delete {scratch}: {e}");
        }
    }
    print!("{}", page?);
    Ok(0)
}

fn scratch_ref(pr: u32) -> String {
    format!("refs/review-brief/{pr}")
}

fn base_ref(pr: u32) -> String {
    format!("refs/review-brief/{pr}-base")
}

/// The full sha of a commit that this clone has.
fn commit(root: &Path, rev: &str) -> Result<String, String> {
    git(root, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")])
}

/// A commit of the clone, fetched by its sha when it is not there.
fn commit_or_fetch(root: &Path, remote: &str, sha: &str) -> Result<String, String> {
    commit(root, sha).or_else(|_| {
        git(root, &["fetch", "--quiet", remote, sha])?;
        commit(root, sha)
    })
}

/// True when `sha` is `head` or stands before it. An error when this clone does not have `sha`: that is not a "no".
fn before(root: &Path, sha: &str, head: &str) -> Result<bool, String> {
    is_ancestor(root, &commit(root, sha)?, head)
}

/// The tip and the merge base of the diff, and a line when they are not the ones that GitHub names. `base.sha` of
/// GitHub stays old until the next push, so an open PR is compared with its base branch as it is now.
fn bases(root: &Path, remote: &str, pr: u32, pull: &Pull, head: &str) -> Result<(String, String, Option<String>), String> {
    let of = |tip: &str| git(root, &["merge-base", tip, head]).map_err(|e| format!("no merge base of the base {tip} and the head {head}: no page ({e})"));
    let named = commit_or_fetch(root, remote, &pull.base).map_err(|e| format!("cannot read the base {} of PR #{pr}: no page ({e})", pull.base));
    if !pull.state.starts_with("open") {
        let tip = named?;
        return Ok((tip.clone(), of(&tip)?, None));
    }
    let fetched = git(root, &["fetch", "--quiet", remote, &format!("+refs/heads/{}:{}", pull.base_name, base_ref(pr))]);
    let Ok(now) = fetched.and_then(|_| commit(root, &base_ref(pr))) else {
        let tip = named?;
        let note = "The fetch of the base branch failed: the merge base is from the base that GitHub names, which can be old.";
        return Ok((tip.clone(), of(&tip)?, Some(note.into())));
    };
    let base = of(&now)?;
    let old = named.and_then(|n| of(&n));
    let note = match old {
        Ok(old) if old == base => None,
        Ok(old) => {
            let n = git(root, &["diff", "--name-only", "-M", &old, head]).map_or("an unknown number of".into(), |t| t.lines().count().to_string());
            Some(format!("GitHub compares with the older merge base `{old}`, {n} files. The files that are not on this page came through the base branch."))
        }
        Err(_) => Some("The base that GitHub names cannot be read: this page uses the base branch as it is now.".into()),
    };
    Ok((now, base, note))
}

/// The page, or an error: with no head there is no page.
pub fn brief(root: &Path, a: &Args, gh: Gh) -> Result<String, String> {
    let repo = match &a.repo {
        Some(r) => r.clone(),
        None => gh(&["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"])?.trim().to_string(),
    };
    let pull = github::pull(gh, &repo, a.pr)?;
    let remote = a.remote.as_str();
    // The one write to the clone: the remote branch, and a scratch ref that `run` deletes.
    let fetched = git(root, &["fetch", "--quiet", remote, "main", &format!("+refs/pull/{}/head:{}", a.pr, scratch_ref(a.pr))]);
    let wanted = a.head.as_deref().unwrap_or(&pull.pr.head);
    let head = commit_or_fetch(root, remote, wanted).map_err(|e| {
        let why = fetched.as_ref().err().unwrap_or(&e);
        format!("cannot read the head {wanted} of PR #{}: no page ({why})", a.pr)
    })?;
    let (tip, base, note) = bases(root, remote, a.pr, &pull, &head)?;

    let run = |args: &[&str]| crate::exec::git(root, args);
    let diff = Code::read(&run, &base, &head)?;
    let graph = usable_graph(root, a, &base);
    let (numbers, rest) = github::issue_numbers(&pull.pr);
    let issues = github::issues(gh, &repo, &numbers);

    let mut first = Section::new("Head and level", 16, 0);
    first.push(format!("Head: `{head}`{}", if head == pull.pr.head { "" } else { " (NOT the head that GitHub names now; the text of the PR, its issues and its commits are those of now)" }));
    first.push(format!("Merge base: `{base}` with {}. State: {}. Author: {}", code(&pull.base_name), pull.state, plain(&pull.pr.author)));
    first.lines.extend(note);
    first.push(quote(&pull.title));
    let lines = |pick: fn(&items::Hunk) -> usize| diff.files.iter().flat_map(|f| &f.hunks).map(pick).sum::<usize>();
    first.push(format!("Size: {} files, +{} -{}", diff.files.len(), lines(|h| h.new.1), lines(|h| h.old.1)));
    let level = github::level(gh, &repo, &pull.pr, &diff.files);
    first.push(format!("Level: {}", level.text));
    first.lines.extend(delta(root, remote, gh, &repo, &pull, &level, &head, &tip));
    first.push(tool(root, remote, fetched.is_ok()));

    let texts: Vec<&str> = std::iter::once(pull.pr.body.as_str()).chain(issues.iter().flatten().map(|i| i.body.as_str())).collect();
    let text = |p: &str| diff.at_head(p);
    let picture = picture::section(
        &picture::promises(&issues, &rest, &pull.pr.unread),
        &picture::purposes(&diff.files, &text),
        &picture::decisions(&diff.files, &texts, &text),
        &picture::not_read(&issues, &rest, &pull.pr.unread),
        &diff.files,
        &cards::cards(root),
    );
    let (functions, readers) = diff.functions(&graph);
    let found = findings(root, gh, &repo, a, &head);
    let title = format!("# Review brief of PR #{} - facts from a tool, no evidence. Read the full diff.", a.pr);
    Ok(render(&title, &[first, picture, functions, readers, diff.tests(root), facts::saved(&diff.files), found]))
}

/// The graph, when it is not older than the merge base.
fn usable_graph(root: &Path, a: &Args, base: &str) -> Result<Graph, String> {
    let path = a.graph.clone().unwrap_or_else(|| root.join("graphify-out/graph.json"));
    let g = Graph::read(&path)?;
    let at = commit(root, &g.commit).map_err(|_| "this clone does not have the commit of the graph".to_string())?;
    if is_ancestor(root, base, &at)? { Ok(g) } else { Err(format!("the graph of {} is older than the merge base", short(&at))) }
}

/// The paths that the commit `sha` changes against the base branch, both paths of a rename.
fn changed_paths(root: &Path, sha: &str, tip: &str) -> Result<Vec<String>, String> {
    let base = git(root, &["merge-base", tip, sha])?;
    let text = git(root, &["-c", "core.quotePath=false", "diff", "--no-renames", "--name-only", &base, sha])?;
    Ok(text.lines().map(str::to_string).collect())
}

/// The class of the commits after the last counted review.
#[allow(clippy::too_many_arguments)]
fn delta(root: &Path, remote: &str, gh: Gh, repo: &str, pull: &Pull, level: &Level, head: &str, tip: &str) -> Vec<String> {
    let lost = Cell::new(0);
    // The paths of a reviewed head; nothing for one that is not before the printed head.
    let read = |sha: &str| -> Result<Option<Vec<String>>, String> {
        let sha = commit_or_fetch(root, remote, sha)?;
        if head != pull.pr.head && !before(root, &sha, head)? {
            return Ok(None);
        }
        changed_paths(root, &sha, tip).map(Some)
    };
    let paths = |sha: &str| {
        read(sha).unwrap_or_else(|_| {
            lost.set(lost.get() + 1);
            None
        })
    };
    let last = github::last_counted(gh, repo, &pull.pr, &level.p1, &paths);
    let mut missing = pull.pr.unread.clone();
    if lost.get() > 0 {
        missing.push(format!("{} reviewed heads that git could not read", lost.get()));
    }
    let (sha, agents) = match last {
        Ok(Some(c)) => c,
        Ok(None) => return vec![none("Counted review", "none that counts for this head or a head before it. Read the full diff.", &missing)],
        Err(e) => return vec![format!("Counted review: not known ({})", plain(&e))],
    };
    if level.p1.is_empty() {
        missing.extend(level.missing.iter().filter(|m| !pull.pr.unread.contains(m)).cloned());
    }
    if sha != pull.pr.head {
        missing.push("a later edit of the review".into());
    }
    let doubt = if missing.is_empty() { String::new() } else { format!(". Check it, NOT READ: {}", plain(&page::list(&missing, 6))) };
    let mut out = vec![format!("Last counted review: head `{sha}` by {}{doubt}", plain(&agents.join(", ")))];
    let class = commit(root, &sha).and_then(|sha| merge_plan_git::delta_between(root, &pull.base_name, tip, head, &sha));
    match class {
        Ok(d) => {
            out.push(format!("Class since then: {} - {}", d.verdict.label(), d.verdict.meaning()));
            out.extend(page::cut(&d.notes.iter().map(|n| quote(n)).collect::<Vec<_>>(), 5));
        }
        Err(e) => out.push(format!("Class since then: not known ({})", plain(&e))),
    }
    out
}

/// The commit of the checkout that runs the tool, and how far it is from `main`.
fn tool(root: &Path, remote: &str, fetched: bool) -> String {
    let main = format!("refs/remotes/{remote}/main");
    let count = |range: String| git(root, &["rev-list", "--count", &range]).ok().and_then(|n| n.parse::<usize>().ok());
    let Ok(at) = commit(root, "HEAD") else { return "Tool: commit not known".into() };
    let mut s = format!("Tool: `{at}`");
    match (count(format!("HEAD..{main}")), count(format!("{main}..HEAD"))) {
        (Some(behind), Some(own)) => {
            s += &if behind > 0 { format!(", {behind} commit(s) BEHIND `{remote}/main`") } else { format!(", not behind `{remote}/main`") };
            if own > 0 {
                s += &format!(", with {own} commit(s) that are NOT on `{remote}/main`");
            }
        }
        _ => s += &format!(", distance to `{remote}/main` not known"),
    }
    if !fetched {
        s += " (the fetch failed: the numbers can be old)";
    }
    s += match git(root, &["status", "--porcelain", "--untracked-files=no"]) {
        Ok(t) if t.is_empty() => "",
        Ok(_) => ", with changes that are not committed",
        Err(_) => ", changes that are not committed: not known",
    };
    s
}

/// The part "Findings of earlier reviews".
fn findings(root: &Path, gh: Gh, repo: &str, a: &Args, head: &str) -> Section {
    let mut s = Section::new("Open findings of earlier reviews", 20, 4);
    let mut f = github::findings(gh, repo, a.pr);
    if a.head.is_some() {
        // An earlier head: what was written about later heads is not a fact about it.
        let mut lost = 0;
        f.open.retain(|x| {
            x.head.as_deref().is_some_and(|h| {
                before(root, h, head).unwrap_or_else(|_| {
                    lost += 1;
                    false
                })
            })
        });
        if lost > 0 {
            f.not_read.push(format!("{lost} findings on heads that this clone does not have"));
        }
        s.push("Only the findings on this head or on a head before it. Comments that name no head are left out.");
    }
    // The ones on this head first, then in the order of GitHub.
    f.open.sort_by_key(|x| x.head.as_deref() != Some(head));
    if !f.open.is_empty() {
        s.push(format!("{} findings, each with its first line only: open the link for the rest.", f.open.len()));
    }
    for x in &f.open {
        s.lines.extend(finding(x, head));
    }
    if f.open.is_empty() {
        s.push(none("Findings", "no BLOCKER and no SHOULD-FIX line found.", &f.not_read));
    }
    if f.resolved > 0 {
        s.push(format!("{} inline findings are in resolved threads{}.", f.resolved, if a.head.is_some() { ", on any head" } else { "" }));
    }
    for n in &f.not_read {
        s.lines.insert(0, format!("Not known: {}", plain(n)));
    }
    s
}

fn finding(f: &Finding, head: &str) -> [String; 2] {
    let at = match f.head.as_deref() {
        Some(h) if h == head => "on this head".to_string(),
        Some(h) => format!("on the earlier head {}: fixed or not, not known", short(h)),
        None => "names no head: fixed or not, not known".to_string(),
    };
    let place = f.place.as_ref().map(|p| format!("{} ", code(p))).unwrap_or_default();
    [quote(&f.text), format!("  {place}{} - {at} - {}", plain(&f.author), plain(&f.url))]
}
