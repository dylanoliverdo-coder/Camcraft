//! Pure parsing and Markdown formatting for `cargo xtask release-notes` (#5346, part 7 of #5153).
//! Provenance: our own release law (docs/process/release.md, .claude/skills/release-cut/SKILL.md).

use std::collections::{BTreeMap, BTreeSet};

use crate::release_bump::{check_notes, one_version_on_top};
use crate::scan::re;

/// One merged PR commit found in `git log <from>..<to>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedCommit {
    pub sha: String,
    pub date: String,
    pub pr: u32,
    pub subject: String,
}

/// PR metadata fetched from GitHub through `gh`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrMeta {
    pub number: u32,
    pub title: String,
    pub body: String,
}

/// Open `P1` or `P2` issue not on the cut list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownIssue {
    pub number: u32,
    pub priority: &'static str,
    pub title: String,
}

/// Parsed `Changelog:` directive from a PR body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangelogEntry {
    None,
    Text(String),
}

/// All inputs needed to render one release section and its changelog rows.
pub struct NotesInput<'a> {
    pub version: &'a str,
    pub from: &'a str,
    pub date: &'a str,
    pub cut_line: &'a str,
    pub commits: &'a [MergedCommit],
    pub prs: &'a BTreeMap<u32, PrMeta>,
    pub known_issues: &'a [KnownIssue],
    pub process_versions: Option<(&'a str, &'a str)>,
}

/// Parses `Merge pull request #<N> ...` into `N`.
pub fn parse_merge_pr_number(subject: &str) -> Option<u32> {
    let rest = subject.trim().strip_prefix("Merge pull request #")?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Extracts `Changelog:` from a PR body (`None` when the line is absent).
pub fn extract_changelog_line(body: &str) -> Option<ChangelogEntry> {
    for raw in body.lines() {
        let trimmed = raw.trim();
        let Some((key, val)) = trimmed.split_once(':') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("changelog") {
            continue;
        }
        let clean = sanitize_cell(val);
        let lower = clean.to_ascii_lowercase();
        let is_none = clean.is_empty()
            || clean == "-"
            || lower == "none"
            || lower.starts_with("none (")
            || lower.starts_with("none.")
            || lower.starts_with("none:")
            || lower.starts_with("none;")
            || lower.starts_with("none -");
        if is_none {
            return Some(ChangelogEntry::None);
        }
        return Some(ChangelogEntry::Text(clean));
    }
    None
}

/// Collapses newlines/whitespace to single spaces and escapes Markdown table pipes.
pub fn sanitize_cell(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|")
}

/// The issues that `body` names with a GitHub closing keyword (`close[sd]`, `fix[es|ed]`,
/// `resolve[sd]`) or with `Refs`, as `<keyword> #N` or `<keyword>: #N`, in ascending order.
pub fn extract_issue_refs(body: &str) -> Vec<u32> {
    let mut set: BTreeSet<u32> = BTreeSet::new();
    if let Ok(rx) = re(r"(?i)\b(?:close[sd]?|fix(?:es|ed)?|resolve[sd]?|refs?)\b:?\s+#(\d+)\b") {
        for cap in rx.captures_iter(body) {
            if let Some(n) = cap.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) {
                set.insert(n);
            }
        }
    }
    set.into_iter().collect()
}

/// True when the PR title or body marks a breaking change.
pub fn is_breaking(title: &str, body: &str) -> bool {
    let head = title.split_once(':').map(|(h, _)| h).unwrap_or("");
    if head.ends_with('!') {
        return true;
    }
    body.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with("BREAKING CHANGE:") || t.starts_with("BREAKING-CHANGE:")
    })
}

/// Conventional commit type from a PR title or commit subject.
pub fn title_kind(title: &str) -> &'static str {
    let prefix = title
        .split_once(':')
        .map(|(h, _)| h.trim_end_matches('!').split('(').next().unwrap_or(""))
        .unwrap_or("")
        .trim();
    match prefix {
        "fix" => "fix",
        "feat" => "feat",
        "docs" => "docs",
        "test" => "test",
        "chore" => "chore",
        "refactor" => "refactor",
        "perf" => "perf",
        "build" => "build",
        "ci" => "ci",
        _ => "other",
    }
}

fn ref_suffix(issues: &[u32], pr: u32) -> String {
    if issues.is_empty() {
        format!("(PR #{pr})")
    } else {
        let parts: Vec<String> = issues.iter().map(|n| format!("#{n}")).collect();
        format!("({}, PR #{pr})", parts.join(", "))
    }
}

/// Builds one `CHANGELOG.md` row, or `None` when the PR says `Changelog: none`.
pub fn build_changelog_row(commit: &MergedCommit, meta: Option<&PrMeta>, version: &str) -> Option<String> {
    let text = match meta.and_then(|m| extract_changelog_line(&m.body)) {
        Some(ChangelogEntry::None) => return None,
        Some(ChangelogEntry::Text(t)) => t,
        None => sanitize_cell(&commit.subject),
    };
    let issues = meta
        .map(|m| extract_issue_refs(&m.body))
        .unwrap_or_default();
    let pr_tag = format!("PR #{}", commit.pr);
    let change = if text.ends_with(')') && text.contains(&pr_tag) {
        text
    } else {
        format!("{text} {}", ref_suffix(&issues, commit.pr))
    };
    Some(format!("| {} | {} | {} | {} |", commit.sha, commit.date, change, version))
}

/// Builds all `CHANGELOG.md` rows in `commits` order (newest first).
pub fn build_changelog_rows(input: &NotesInput<'_>) -> Vec<String> {
    input
        .commits
        .iter()
        .filter_map(|c| build_changelog_row(c, input.prs.get(&c.pr), input.version))
        .collect()
}

fn row_pr_and_sha(row: &str) -> Option<(String, Option<u32>)> {
    let cols: Vec<&str> = row.split('|').collect();
    if cols.len() < 5 {
        return None;
    }
    let sha = cols[1].trim().to_string();
    let pr = re(r"\bPR #(\d+)\b")
        .ok()
        .and_then(|rx| rx.captures(row))
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u32>().ok());
    Some((sha, pr))
}

fn row_version(row: &str) -> Option<&str> {
    let trimmed = row.trim();
    if !trimmed.starts_with('|') {
        return None;
    }
    let parts: Vec<&str> = trimmed.trim_matches('|').split('|').collect();
    parts.last().map(|s| s.trim())
}

fn rewrite_unreleased(row: &str, version: &str) -> String {
    if !row_version(row).is_some_and(|v| v.eq_ignore_ascii_case("unreleased")) {
        return row.to_string();
    }
    if let Some(pos) = row.rfind('|')
        && let Some(prev) = row[..pos].rfind('|')
    {
        return format!("{}| {version} {}", &row[..prev], &row[pos..]);
    }
    row.to_string()
}

/// Inserts `new_rows` after the `|---|---|---|...|` separator and promotes `Unreleased` rows.
pub fn update_changelog(existing: &str, new_rows: &[String], version: &str) -> Result<String, String> {
    let sep_idx = existing
        .lines()
        .position(|l| l.trim().starts_with("|---"))
        .ok_or_else(|| "CHANGELOG.md has no Markdown table separator '|---|...|'".to_string())?;
    let lines: Vec<&str> = existing.lines().collect();
    let (head, tail) = (&lines[..=sep_idx], &lines[sep_idx + 1..]);

    let new_keys: Vec<(String, Option<u32>)> = new_rows.iter().filter_map(|r| row_pr_and_sha(r)).collect();
    let mut seen_prs: BTreeSet<u32> = BTreeSet::new();
    let mut seen_shas: BTreeSet<String> = BTreeSet::new();
    let mut kept_tail: Vec<String> = Vec::new();
    for &raw in tail {
        let row = rewrite_unreleased(raw, version);
        let is_this_version = row_version(&row) == Some(version);
        if is_this_version && let Some((sha, pr)) = row_pr_and_sha(&row) {
            let collides = new_keys
                .iter()
                .any(|(ns, np)| *ns == sha || (pr.is_some() && pr == *np));
            if collides {
                continue;
            }
            if let Some(p) = pr {
                seen_prs.insert(p);
            }
            seen_shas.insert(sha);
        }
        kept_tail.push(row);
    }

    let mut out: Vec<String> = head.iter().map(|s| (*s).to_string()).collect();
    for r in new_rows {
        if let Some((sha, pr)) = row_pr_and_sha(r)
            && (seen_shas.contains(&sha) || pr.is_some_and(|p| seen_prs.contains(&p)))
        {
            continue;
        }
        out.push(r.clone());
    }
    out.extend(kept_tail);
    let mut joined = out.join("\n");
    joined.push('\n');
    Ok(joined)
}

/// Renders one `RELEASE_NOTES.md` section (without the trailing `---` separator).
pub fn render_release_notes_section(input: &NotesInput<'_>) -> String {
    let mut out = String::new();
    out.push_str(&format!("# CamCraft {} (clean-room implementation)\n\n", input.version));
    out.push_str(&format!("Released {}.\n", input.date));

    let breaking: Vec<(&MergedCommit, &PrMeta)> = input
        .commits
        .iter()
        .filter_map(|c| input.prs.get(&c.pr).filter(|m| is_breaking(&m.title, &m.body)).map(|m| (c, m)))
        .collect();
    if !breaking.is_empty() {
        out.push_str("\n## Breaking\n");
        out.push_str("This release has breaking changes.\n");
        for (c, m) in breaking {
            let issues = extract_issue_refs(&m.body);
            out.push_str(&format!("- **{}** {}\n", sanitize_cell(&m.title), ref_suffix(&issues, c.pr)));
        }
    }

    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for c in input.commits {
        let title = input.prs.get(&c.pr).map(|m| m.title.as_str()).unwrap_or(&c.subject);
        *counts.entry(title_kind(title)).or_default() += 1;
    }
    out.push_str(&format!("\n{} pull request(s) merged since {}.", input.commits.len(), input.from));
    if !counts.is_empty() {
        let parts: Vec<String> = counts.iter().map(|(k, v)| format!("{v} `{k}`")).collect();
        out.push_str(&format!(" By title prefix: {}.", parts.join(", ")));
    }
    out.push('\n');

    let highlights: Vec<String> = input
        .commits
        .iter()
        .filter_map(|c| {
            let meta = input.prs.get(&c.pr);
            let text = match meta.and_then(|m| extract_changelog_line(&m.body)) {
                Some(ChangelogEntry::None) => return None,
                Some(ChangelogEntry::Text(t)) => t,
                None => sanitize_cell(&c.subject),
            };
            let issues = meta.map(|m| extract_issue_refs(&m.body)).unwrap_or_default();
            Some(format!("- {text} {}", ref_suffix(&issues, c.pr)))
        })
        .collect();
    if !highlights.is_empty() {
        out.push_str("\n## Highlights\n");
        for h in highlights {
            out.push_str(&h);
            out.push('\n');
        }
    }

    out.push_str("\n## Known issues\n");
    out.push_str(&format!(
        "Cut line: {}. Open `P1` and `P2` issues not on the cut list ({}):\n",
        input.cut_line,
        input.known_issues.len()
    ));
    if input.known_issues.is_empty() {
        out.push_str("None.\n");
    } else {
        for ki in input.known_issues {
            out.push_str(&format!("- #{} ({}): {}\n", ki.number, ki.priority, sanitize_cell(&ki.title)));
        }
    }

    if let Some((old_pv, new_pv)) = input.process_versions
        && old_pv != new_pv
    {
        out.push_str("\n## Process changes\n");
        out.push_str(&format!("`PROCESS_VERSION` went from {old_pv} to {new_pv} (pinned issue #681).\n"));
    }

    out.trim_end().to_string()
}

/// The complete version token of a `# CamCraft <version> ...` section header.
pub fn header_version(line: &str) -> Option<&str> {
    let mut words = line.trim_start_matches('#').split_whitespace();
    (line.starts_with('#') && words.next() == Some("CamCraft")).then(|| words.next()).flatten()
}

/// Prepends (or replaces an existing top section for `version` in) `RELEASE_NOTES.md`, then validates with `check_notes`.
/// Refuses to replace a top section that also holds an older version (#9491).
pub fn update_release_notes(existing: &str, version: &str, section: &str) -> Result<String, String> {
    let trimmed = existing.trim_start_matches('\u{feff}');
    let updated = if trimmed.is_empty() {
        format!("{section}\n\n---\n")
    } else {
        let lines: Vec<&str> = trimmed.lines().map(str::trim_end).collect();
        let first_head = lines.first().copied().unwrap_or_default();
        if let Some(dash) = lines.iter().position(|l| *l == "---")
            && header_version(first_head) == Some(version)
        {
            // All text up to that `---` goes: an older version in it would be lost.
            one_version_on_top(&lines)?;
            let rest = lines.get(dash + 1..).unwrap_or_default().join("\n");
            if rest.trim().is_empty() {
                format!("{section}\n\n---\n")
            } else {
                format!("{section}\n\n---\n{}\n", rest.trim_end())
            }
        } else {
            format!("{section}\n\n---\n\n{trimmed}")
        }
    };
    check_notes(&updated, version)?;
    Ok(updated)
}
