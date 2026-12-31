//! What `cargo xtask review-brief` reads from GitHub (#9750): the PR, its issues, the level, the last counted review
//! and the findings of earlier reviews. It only reads. Text of a PR, a review or a comment is data: the page quotes it.
//! One rule for each read that has a limit or can fail: what it left out goes to the page, with its number.
//! Provenance: our own review process (`docs/process/review.md` **Review tier**), through `reviewed_heads`.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use regex::Regex;

use crate::json::{self, Json};
use crate::reviewed_heads::{self, ReadyPr};
use crate::reviewed_heads_graphql::{left_out, read_list};
use crate::review_brief::items::FileDiff;
use crate::review_brief::page::{list, plain};
use crate::review_brief::picture::Issue;

pub type Gh<'a> = &'a dyn Fn(&[&str]) -> Result<String, String>;

/// More issues than this are not read.
const ISSUES: usize = 5;

/// A PR and the facts that `ReadyPr` has no field for.
pub struct Pull {
    pub pr: ReadyPr,
    pub title: String,
    pub state: String,
    pub base_name: String,
    pub base: String,
}

pub fn pull(gh: Gh, repo: &str, number: u32) -> Result<Pull, String> {
    let (owner, name) = repo.split_once('/').ok_or_else(|| format!("bad repo '{repo}'"))?;
    let raw = reviewed_heads::fetch_pr(owner, name, number, &mut |a: &[&str]| gh(a))?;
    let pr = reviewed_heads::parse_pr(&raw, owner, name, number, true, gh)?.ok_or_else(|| format!("no PR #{number}"))?;
    // The REST answer: an older `gh` (2.46) has no `baseRefOid` in `gh pr view --json`.
    let more = gh(&["api", &format!("repos/{repo}/pulls/{number}")])?;
    let more = json::parse(more.trim()).ok_or_else(|| format!("bad JSON for PR #{number}"))?;
    let text = |j: Option<&Json>, k: &str| j.and_then(|j| j.text(k)).unwrap_or_default().to_string();
    let is = |k: &str| more.get(k).is_some_and(Json::is_true);
    let state = if is("merged") { "merged".to_string() } else { text(Some(&more), "state").to_lowercase() };
    let draft = if is("draft") { ", draft" } else { "" };
    let base = more.get("base");
    Ok(Pull { pr, title: text(Some(&more), "title"), state: state + draft, base_name: text(base, "ref"), base: text(base, "sha") })
}

/// The numbers of the issues that the brief reads, and of the linked ones that it does not read: the ones that the PR
/// closes come first, then the ones that it names.
pub fn issue_numbers(pr: &ReadyPr) -> (Vec<u32>, Vec<u32>) {
    let linked = reviewed_heads::pr_linked_issues(pr);
    let closes = |n: &u32| pr.closing_issues.contains(n);
    let mut all: Vec<u32> = linked.iter().copied().filter(closes).collect();
    all.extend(linked.iter().copied().filter(|n| !closes(n)));
    let rest = all.split_off(all.len().min(ISSUES));
    (all, rest)
}

/// The issues with these numbers.
pub fn issues(gh: Gh, repo: &str, numbers: &[u32]) -> Result<Vec<Issue>, String> {
    let mut out = Vec::new();
    for &number in numbers {
        let raw = gh(&["issue", "view", &number.to_string(), "--repo", repo, "--json", "title,body,comments"])?;
        let j = json::parse(raw.trim()).ok_or_else(|| format!("bad JSON for issue #{number}"))?;
        let comments = j.get("comments").map(|c| c.items().len());
        out.push(Issue { number, comments, title: j.text("title").unwrap_or_default().into(), body: j.text("body").unwrap_or_default().into() });
    }
    Ok(out)
}

/// The level, the linked `P1` issues, and what nobody read that can make the level higher.
pub struct Level {
    pub text: String,
    pub p1: BTreeSet<u32>,
    pub missing: Vec<String>,
}

/// The paths that the diff of the printed head changes, with the old ones of renames.
pub fn paths(files: &[FileDiff]) -> Vec<String> {
    let all: BTreeSet<&String> = files.iter().flat_map(|f| [&f.path, &f.old]).collect();
    all.into_iter().cloned().collect()
}

/// The level by the paths of the diff and by the `P1` label of the linked issues (**Review tier**). `ReadyPr::files`
/// is the list of the newest head: it is not used here.
pub fn level(gh: Gh, repo: &str, pr: &ReadyPr, files: &[FileDiff]) -> Level {
    let (read, rest) = issue_numbers(pr);
    let mut unread = rest.len();
    let mut p1 = BTreeSet::new();
    for i in read {
        match reviewed_heads::label_events(repo, i, &mut |a: &[&str]| gh(a)) {
            Ok(ev) if reviewed_heads::issue_is_p1_for_pr(&ev, &pr.created_at) => {
                p1.insert(i);
            }
            Ok(_) => {}
            Err(_) => unread += 1,
        }
    }
    let mut missing = pr.unread.clone();
    if unread > 0 {
        missing.push(format!("the `P1` label of {unread} linked issues"));
    }
    let names: Vec<String> = p1.iter().map(|n| format!("#{n}")).collect();
    let higher = plain(&list(&missing, 6));
    let text = match (p1.is_empty(), reviewed_heads::is_safety_pr(&paths(files))) {
        (false, _) => format!("safety floor, two counted reviews (`P1`: {})", names.join(", ")),
        (true, true) if missing.is_empty() => "safety floor (by the paths), no linked issue is `P1`".to_string(),
        (true, true) => format!("safety floor (by the paths). One or two counted reviews: not known. NOT READ: {higher}"),
        (true, false) if missing.is_empty() => "normal by the paths. The words of the diff can still make it a safety PR: check that rule yourself".to_string(),
        (true, false) => format!("not known. Normal by the paths, but NOT READ, so the level can be higher: {higher}"),
    };
    Level { text, p1, missing }
}

/// The head of the last counted review, and its agents. `paths` gives the paths that a reviewed head itself changes, or
/// `None` for a head that does not belong here or that nobody could read: a review is judged by the files of its own
/// head, never by `ReadyPr::files` of the newest one.
pub fn last_counted(gh: Gh, repo: &str, pr: &ReadyPr, p1: &BTreeSet<u32>, paths: &dyn Fn(&str) -> Option<Vec<String>>) -> Result<Option<(String, Vec<String>)>, String> {
    let (collaborators, rule_from) = reviewed_heads::counting_rule(repo, &mut |a: &[&str]| gh(a))?;
    let mut records: Vec<_> = pr.records.iter().filter_map(|r| Some((&r.timestamp, marker(&r.body)?))).collect();
    records.sort_by(|a, b| b.0.cmp(a.0));
    let mut seen = BTreeSet::new();
    for (_, sha) in records {
        if !seen.insert(sha.clone()) {
            continue;
        }
        let Some(files) = paths(&sha) else { continue };
        let committed = pr.head_committed_date.clone().filter(|_| sha == pr.head);
        let at = ReadyPr { head: sha.clone(), head_committed_date: committed, files, ..pr.clone() };
        let c = reviewed_heads::count_pr(&at, &collaborators, &rule_from, p1);
        if c.have > 0 {
            return Ok(Some((sha, c.agents)));
        }
    }
    Ok(None)
}

/// The head that a review record names.
pub fn marker(body: &str) -> Option<String> {
    let sha = body.strip_prefix("<!-- pr-reviewer: ")?.split(" -->").next()?;
    (sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sha.to_string())
}

/// One BLOCKER or SHOULD-FIX line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub text: String,
    pub author: String,
    pub url: String,
    /// The head that the review read; `None` for a comment with no marker.
    pub head: Option<String>,
    /// The file and line of an inline comment.
    pub place: Option<String>,
}

/// The lines of a review that start a finding. "0 BLOCKER" and a row of a table are none.
pub fn finding_lines(body: &str) -> Vec<String> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^[\s#>*`_\-\[(]*(?:\d+[.)]\s*)?[\s*`_\[(]*(?:BLOCKER|SHOULD-FIX)\b").ok());
    body.lines().filter(|l| re.as_ref().is_some_and(|r| r.is_match(l))).map(|l| l.trim().to_string()).collect()
}

pub(super) const THREADS: &str = "query($owner:String!, $name:String!, $number:Int!) { repository(owner:$owner, name:$name) { pullRequest(number:$number) { reviewThreads(first:100) { totalCount nodes { isResolved path line originalLine comments(first:100) { totalCount nodes { body url author { login } originalCommit { oid } } } } } } } }";

/// What the reviews found: the findings, the number of resolved threads, and what was not read.
#[derive(Debug, Default)]
pub struct Findings {
    pub open: Vec<Finding>,
    pub resolved: usize,
    pub not_read: Vec<String>,
}

pub fn findings(gh: Gh, repo: &str, number: u32) -> Findings {
    let mut out = Findings::default();
    if let Err(e) = threads(gh, repo, number, &mut out) {
        out.not_read.push(format!("the inline comments ({e})"));
    }
    for (what, path) in [("the reviews", format!("repos/{repo}/pulls/{number}/reviews")), ("the comments", format!("repos/{repo}/issues/{number}/comments"))] {
        match gh(&["api", &path, "--paginate", "--jq", ".[] | {body, url: .html_url, login: .user.login} | tojson"]) {
            Ok(raw) => {
                let mut broken = 0;
                for line in raw.lines().filter(|l| !l.trim().is_empty()) {
                    let Some(j) = json::parse(line) else {
                        broken += 1;
                        continue;
                    };
                    let body = j.text("body").unwrap_or_default();
                    let new = |text| Finding { text, author: j.text("login").unwrap_or_default().into(), url: j.text("url").unwrap_or_default().into(), head: marker(body), place: None };
                    out.open.extend(finding_lines(body).into_iter().map(new));
                }
                if broken > 0 {
                    out.not_read.push(format!("{broken} of {what} (bad JSON)"));
                }
            }
            Err(e) => out.not_read.push(format!("{what} ({e})")),
        }
    }
    out
}

fn threads(gh: Gh, repo: &str, number: u32, out: &mut Findings) -> Result<(), String> {
    let (owner, name) = repo.split_once('/').ok_or("bad repo")?;
    let raw = gh(&["api", "graphql", "-f", &format!("query={THREADS}"), "-F", &format!("owner={owner}"), "-F", &format!("name={name}"), "-F", &format!("number={number}")])?;
    let doc = json::parse(raw.trim()).ok_or("bad JSON")?;
    let conn = ["data", "repository", "pullRequest", "reviewThreads"].iter().try_fold(&doc, |j, k| j.get(k)).ok_or("no reviewThreads")?;
    let (list, missing) = read_list(Some(conn));
    out.not_read.extend(left_out("threads of inline comments", missing(0)));
    let number = |j: Option<&Json>| if let Some(Json::Num(n)) = j { Some(*n as usize) } else { None };
    let mut replies = Some(0);
    for t in list {
        let (nodes, missing) = read_list(t.get("comments"));
        replies = replies.zip(missing(0)).map(|(a, b)| a + b);
        let resolved = t.get("isResolved").is_some_and(Json::is_true);
        let line = number(t.get("line")).or_else(|| number(t.get("originalLine")));
        let path = t.text("path").unwrap_or_default();
        // Each finding of each comment: a comment can hold two, and a reply can bring a new one.
        for (c, text) in nodes.iter().flat_map(|c| finding_lines(c.text("body").unwrap_or_default()).into_iter().map(move |l| (c, l))) {
            if resolved {
                out.resolved += 1;
                continue;
            }
            out.open.push(Finding {
                text,
                author: c.get("author").and_then(|a| a.text("login")).unwrap_or_default().into(),
                url: c.text("url").unwrap_or_default().into(),
                head: c.get("originalCommit").and_then(|o| o.text("oid")).map(str::to_string),
                place: Some(line.map_or_else(|| path.to_string(), |l| format!("{path}:{l}"))),
            });
        }
    }
    out.not_read.extend(left_out("replies in long threads of inline comments", replies));
    Ok(())
}
