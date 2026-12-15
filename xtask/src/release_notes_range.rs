//! The commit range of `cargo xtask release-notes`: the default start tag, the range check and the
//! merged PR commits of the range (#5346, part 7 of #5153).
//! Provenance: our own release law (docs/process/release.md, .claude/skills/release-cut/SKILL.md).

use std::path::Path;

use crate::exec::git;
use crate::release_notes_fmt::{parse_merge_pr_number, MergedCommit};

/// `X.Y.Z` (or a `vX.Y.Z` tag) as numbers, so that `0.9.0` sorts before `0.10.0`.
pub fn version_key(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let key = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(key)
}

/// The newest tag in `tags` that is older than `version`. `tags` holds only tags in the history of `--to`.
pub fn pick_from_tag<'a>(tags: impl IntoIterator<Item = &'a str>, version: &str) -> Option<&'a str> {
    let wanted = version_key(version)?;
    tags.into_iter()
        .filter_map(|t| version_key(t).filter(|k| *k < wanted).map(|k| (k, t.trim())))
        .max_by_key(|(k, _)| *k)
        .map(|(_, t)| t)
}

/// The default `--from`: the newest `vX.Y.0` tag that is an ancestor of `to` and older than `version`.
pub fn default_from_tag(root: &Path, version: &str, to: &str) -> Result<String, String> {
    commit_of(root, to, "--to")?;
    let out = git(root, &["tag", "-l", "v*.*.0", "--merged", to])?;
    pick_from_tag(out.lines(), version).map(str::to_string).ok_or_else(|| {
        format!("no vX.Y.0 tag older than {version} is in the history of '{to}'; pass --from <ref>")
    })
}

fn commit_of(root: &Path, git_ref: &str, flag: &str) -> Result<String, String> {
    let spec = format!("{git_ref}^{{commit}}");
    git(root, &["rev-parse", "--verify", "--quiet", &spec])
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{flag} '{git_ref}' is not a commit in this repository"))
}

/// Refuses a range whose start is not in the history of its end (reversed, diverged or unrelated).
pub fn check_range(root: &Path, from: &str, to: &str) -> Result<(), String> {
    let from_sha = commit_of(root, from, "--from")?;
    let to_sha = commit_of(root, to, "--to")?;
    let base = git(root, &["merge-base", &from_sha, &to_sha]).map_err(|_| {
        format!("release-notes range {from}..{to} is unrelated: '{from}' and '{to}' share no history")
    })?;
    if base.trim() != from_sha {
        return Err(format!(
            "release-notes range {from}..{to} is reversed or diverged: '{from}' is not an ancestor of '{to}'"
        ));
    }
    Ok(())
}

pub fn merged_commits(root: &Path, from: &str, to: &str) -> Result<Vec<MergedCommit>, String> {
    check_range(root, from, to)?;
    let range = format!("{from}..{to}");
    let out = git(
        root,
        &["log", "--first-parent", "--merges", "--format=%h%x09%cs%x09%s", &range],
    )?;
    let mut list = Vec::new();
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        let parts: Vec<&str> = line.splitn(3, '\t').collect();
        let [sha, date, subject] = parts.as_slice() else {
            return Err(format!("unexpected git log row: {line}"));
        };
        if let Some(pr) = parse_merge_pr_number(subject) {
            list.push(MergedCommit {
                sha: (*sha).to_string(),
                date: (*date).to_string(),
                pr,
                subject: (*subject).to_string(),
            });
        }
    }
    Ok(list)
}
