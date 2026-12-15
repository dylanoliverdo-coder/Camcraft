//! `cargo xtask release-notes`: write RELEASE_NOTES.md, CHANGELOG.md rows, and known issues
//! from merged PRs and open P1/P2 issues via `gh` (#5346, part 7 of #5153).
//! Provenance: our own release law (docs/process/release.md, .claude/skills/release-cut/SKILL.md).

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

use crate::decisions::valid_version;
use crate::exec::{git, stamp};
use crate::json::{self, Json};
use crate::known_fail::REPO;
use crate::release_notes_fmt::{
    build_changelog_rows, render_release_notes_section, update_changelog, update_release_notes, KnownIssue,
    NotesInput, PrMeta,
};
use crate::release_notes_range::{default_from_tag, merged_commits};

/// The one `--json` field list of both PR metadata calls. `closingIssuesReferences` is not in it:
/// gh 2.45 and 2.46 refuse that field, so the issue references come from the PR body.
pub const PR_JSON_FIELDS: &str = "number,title,body";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub version: String,
    pub from: Option<String>,
    pub to: String,
    pub repo: String,
    pub cut_list: BTreeSet<u32>,
    pub date: Option<String>,
    pub cut_line: Option<String>,
    pub dry_run: bool,
}

pub fn parse(args: &[String]) -> Result<Args, String> {
    let mut version: Option<String> = None;
    let mut from: Option<String> = None;
    let mut to = "HEAD".to_string();
    let mut repo = REPO.to_string();
    let mut cut_list = BTreeSet::new();
    let mut date: Option<String> = None;
    let mut cut_line: Option<String> = None;
    let mut dry_run = false;

    let mut i = 0;
    while i < args.len() {
        let take = |flag: &str, idx: usize| -> Result<String, String> {
            args.get(idx + 1)
                .filter(|s| !s.starts_with('-'))
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match args[i].as_str() {
            "--version" => {
                version = Some(take("--version", i)?);
                i += 2;
            }
            "--from" => {
                from = Some(take("--from", i)?);
                i += 2;
            }
            "--to" => {
                to = take("--to", i)?;
                i += 2;
            }
            "--repo" => {
                repo = take("--repo", i)?;
                i += 2;
            }
            "--cut-list" => {
                let raw = take("--cut-list", i)?;
                for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    let n: u32 = part
                        .trim_start_matches('#')
                        .parse()
                        .map_err(|_| format!("bad issue number '{part}' in --cut-list"))?;
                    cut_list.insert(n);
                }
                i += 2;
            }
            "--date" => {
                date = Some(take("--date", i)?);
                i += 2;
            }
            "--cut-line" => {
                cut_line = Some(take("--cut-line", i)?);
                i += 2;
            }
            "--dry-run" => {
                dry_run = true;
                i += 1;
            }
            other => return Err(format!("unknown release-notes option '{other}'")),
        }
    }

    let version = version.ok_or_else(|| "release-notes needs --version X.Y.Z".to_string())?;
    if !valid_version(&version) {
        return Err(format!("--version must be X.Y.Z, got '{version}'"));
    }
    Ok(Args {
        version,
        from,
        to,
        repo,
        cut_list,
        date,
        cut_line,
        dry_run,
    })
}

pub fn run(root: &Path, raw: &[String]) -> Result<i32, String> {
    let a = parse(raw)?;
    let msg = generate(root, &a, |args| run_gh(root, args))?;
    println!("{msg}");
    Ok(0)
}

pub fn generate(
    root: &Path,
    a: &Args,
    mut gh: impl FnMut(&[&str]) -> Result<String, String>,
) -> Result<String, String> {
    let from = match &a.from {
        Some(f) => f.clone(),
        None => default_from_tag(root, &a.version, &a.to)?,
    };
    let commits = merged_commits(root, &from, &a.to)?;
    let needed: Vec<u32> = commits.iter().map(|c| c.pr).collect();
    let prs = fetch_merged_prs(&a.repo, &needed, &mut gh)?;
    let known_issues = fetch_known_issues(&a.repo, &a.cut_list, &mut gh)?;

    let (today, utc_min) = utc_now_strings();
    let date = a.date.as_deref().unwrap_or(&today);
    let cut_line = a.cut_line.as_deref().unwrap_or(&utc_min);
    let pv_from = process_version_at(root, &from);
    let pv_to = process_version_at(root, &a.to);
    let pv_pair = pv_from.as_deref().zip(pv_to.as_deref());

    let input = NotesInput {
        version: &a.version,
        from: &from,
        date,
        cut_line,
        commits: &commits,
        prs: &prs,
        known_issues: &known_issues,
        process_versions: pv_pair,
    };

    let rows = build_changelog_rows(&input);
    let section = render_release_notes_section(&input);

    let changelog_path = root.join("CHANGELOG.md");
    let existing_changelog = read_optional(&changelog_path)?;
    let existing_changelog = if existing_changelog.trim().is_empty() {
        "# Changelog\n\n| Commit | Date | Change | Version |\n|---|---|---|---|\n".to_string()
    } else {
        existing_changelog
    };
    let updated_changelog = update_changelog(&existing_changelog, &rows, &a.version)?;

    let notes_path = root.join("RELEASE_NOTES.md");
    let existing_notes = read_optional(&notes_path)?;
    let updated_notes = update_release_notes(&existing_notes, &a.version, &section)?;

    if a.dry_run {
        return Ok(format!(
            "{section}\n\n--- CHANGELOG rows ({}) ---\n{}",
            rows.len(),
            rows.join("\n")
        ));
    }

    std::fs::write(&notes_path, updated_notes).map_err(|e| format!("write {}: {e}", notes_path.display()))?;
    std::fs::write(&changelog_path, updated_changelog)
        .map_err(|e| format!("write {}: {e}", changelog_path.display()))?;
    Ok(format!(
        "wrote {} ({} merged PR(s), {} changelog row(s), {} known issue(s))",
        a.version,
        commits.len(),
        rows.len(),
        known_issues.len()
    ))
}

fn read_optional(path: &Path) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}

fn utc_now_strings() -> (String, String) {
    let s = stamp(SystemTime::now());
    let (y, m, d, hh, mm) = (
        s.get(0..4).unwrap_or("1970"),
        s.get(4..6).unwrap_or("01"),
        s.get(6..8).unwrap_or("01"),
        s.get(9..11).unwrap_or("00"),
        s.get(11..13).unwrap_or("00"),
    );
    (format!("{y}-{m}-{d}"), format!("{y}-{m}-{d}T{hh}:{mm}Z"))
}

fn process_version_at(root: &Path, git_ref: &str) -> Option<String> {
    git(root, &["show", &format!("{git_ref}:.claude/PROCESS_VERSION")])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn run_gh(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("gh")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => {
                "gh CLI is missing from PATH; install GitHub CLI (`gh`) to generate release notes".to_string()
            }
            _ => format!("gh {}: {e}", args.join(" ")),
        })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("gh {} failed: {}", args.join(" "), err.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn json_u32(v: &Json) -> Option<u32> {
    match v {
        Json::Num(n) if n.is_finite() && *n >= 0.0 && *n <= f64::from(u32::MAX) && n.fract() == 0.0 => {
            Some(*n as u32)
        }
        _ => None,
    }
}

fn parse_pr_obj(obj: &Json) -> Result<PrMeta, String> {
    let number = obj
        .get("number")
        .and_then(json_u32)
        .ok_or_else(|| "PR JSON missing numeric 'number'".to_string())?;
    let title = obj.text("title").unwrap_or_default().to_string();
    let body = obj.text("body").unwrap_or_default().to_string();
    Ok(PrMeta { number, title, body })
}

pub fn fetch_merged_prs(
    repo: &str,
    needed: &[u32],
    gh: &mut impl FnMut(&[&str]) -> Result<String, String>,
) -> Result<BTreeMap<u32, PrMeta>, String> {
    let mut map = BTreeMap::new();
    if needed.is_empty() {
        return Ok(map);
    }
    let raw = gh(&[
        "pr",
        "list",
        "-R",
        repo,
        "--state",
        "merged",
        "--limit",
        "500",
        "--json",
        PR_JSON_FIELDS,
    ])?;
    let parsed = json::parse(&raw).ok_or_else(|| "invalid JSON from `gh pr list`".to_string())?;
    for item in parsed.items() {
        let meta = parse_pr_obj(item)?;
        map.insert(meta.number, meta);
    }
    for &pr in needed {
        if map.contains_key(&pr) {
            continue;
        }
        let n_str = pr.to_string();
        let one = gh(&[
            "pr",
            "view",
            &n_str,
            "-R",
            repo,
            "--json",
            PR_JSON_FIELDS,
        ])?;
        let obj = json::parse(&one).ok_or_else(|| format!("invalid JSON from `gh pr view {pr}`"))?;
        let meta = parse_pr_obj(&obj)?;
        map.insert(meta.number, meta);
    }
    Ok(map)
}

pub fn fetch_known_issues(
    repo: &str,
    cut_list: &BTreeSet<u32>,
    gh: &mut impl FnMut(&[&str]) -> Result<String, String>,
) -> Result<Vec<KnownIssue>, String> {
    let raw = gh(&[
        "issue",
        "list",
        "-R",
        repo,
        "--state",
        "open",
        "--search",
        "label:P1,P2",
        "--limit",
        "200",
        "--json",
        "number,title,labels",
    ])?;
    let parsed = json::parse(&raw).ok_or_else(|| "invalid JSON from `gh issue list`".to_string())?;
    let mut out = Vec::new();
    for item in parsed.items() {
        let number = item
            .get("number")
            .and_then(json_u32)
            .ok_or_else(|| "issue JSON missing numeric 'number'".to_string())?;
        if cut_list.contains(&number) {
            continue;
        }
        let labels: Vec<&str> = item
            .get("labels")
            .map(Json::items)
            .unwrap_or_default()
            .iter()
            .filter_map(|l| l.text("name"))
            .collect();
        if labels.contains(&"cut-list") {
            continue;
        }
        let priority = if labels.contains(&"P1") {
            "P1"
        } else if labels.contains(&"P2") {
            "P2"
        } else {
            continue;
        };
        let title = item.text("title").unwrap_or_default().to_string();
        out.push(KnownIssue {
            number,
            priority,
            title,
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.number));
    Ok(out)
}
