//! Pins the page of `review-brief` (#9750) on small git repositories: the readers outside the diff, the graph and its
//! absence, the salt line, the line limit, a head that nobody can read and the quotation of foreign text.
//! Provenance: the tests that issue #9750 and its comment name; our own code.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::facts::{Code, saved};
use super::github::{findings, issue_numbers, issues};
use super::graph::Graph;
use super::items::FileDiff;
use super::page::{PAGE, Section, quote, render};
use super::picture::{Issue, promises};
use super::{Args, brief, parse};
use crate::reviewed_heads::{ReadyPr, parse_pr};
use crate::reviewed_heads_graphql::{left_out, read_list};

pub(super) struct Repo(pub PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost", "-c", "commit.gpgsign=false"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

impl Repo {
    /// A repository with one commit of `files`; `edit` then gives the second commit.
    pub(super) fn new(name: &str, files: &[(&str, String)], edit: &[(&str, String)]) -> (Repo, String, String) {
        let dir = std::env::temp_dir().join(format!("camcraft-review-brief-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        let commit = |files: &[(&str, String)]| {
            for (p, t) in files {
                let p = dir.join(p);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, t).unwrap();
            }
            git(&dir, &["add", "."]);
            git(&dir, &["commit", "-q", "-m", "c"]);
            git(&dir, &["rev-parse", "HEAD"])
        };
        let (base, head) = (commit(files), commit(edit));
        (Repo(dir), base, head)
    }
}

pub(super) const LIB: &str = "crates/a/src/lib.rs";

pub(super) fn lib(body: &str) -> String {
    format!("//! Lib.\n\npub fn depth(z: f64) -> f64 {{\n    {body}\n}}\n\nfn near() -> f64 {{\n    depth(1.0)\n}}\n")
}

/// One changed function, a caller in its file and one in a different crate.
fn two_callers(name: &str) -> (Repo, String, String) {
    let other = "//! Use.\n// depth( in a comment\npub fn far() -> f64 {\n    a::depth(2.0)\n}\n";
    Repo::new(name, &[(LIB, lib("z")), ("crates/b/src/use.rs", other.into())], &[(LIB, lib("z + 1.0"))])
}

pub(super) fn readers(repo: &Repo, base: &str, head: &str, graph: &Result<Graph, String>) -> String {
    let run = |args: &[&str]| crate::exec::git(&repo.0, args);
    let (functions, readers) = Code::read(&run, base, head).unwrap().functions(graph);
    render("t", &[functions, readers])
}

#[test]
fn a_changed_function_names_its_two_callers_outside_the_diff_and_says_that_no_graph_is_there() {
    let (repo, base, head) = two_callers("two");
    let page = readers(&repo, &base, &head, &Err("there is no graph".into()));
    assert!(page.contains("- `crates/a/src/lib.rs`: `depth` 3-5"), "{page}");
    assert!(page.contains("No graph: there is no graph."), "{page}");
    assert!(page.contains("by name only: `crates/a/src/lib.rs:8`, `crates/b/src/use.rs:4`"), "{page}");
    assert!(!page.contains("use.rs:2"), "a comment is no caller: {page}");
}

#[test]
fn a_caller_of_the_graph_has_no_mark_and_one_that_only_the_search_finds_is_by_name_only() {
    let (repo, base, head) = two_callers("graph");
    let graph = format!(
        r#"{{"nodes":[{{"id":"d","label":"depth()","source_file":"{LIB}"}}],"links":[{{"target":"d","relation":"calls","confidence":"EXTRACTED","source_file":"{LIB}","source_location":"L7"}}],"built_at_commit":"{head}"}}"#
    );
    let page = readers(&repo, &base, &head, &Graph::parse(graph));
    assert!(page.contains("called at: `crates/a/src/lib.rs:8`; by name only: `crates/b/src/use.rs:4`"), "{page}");
}

#[test]
fn three_hundred_callers_stay_under_the_limit_and_the_page_gives_the_number_that_it_left_out() {
    let calls: String = (0..300).map(|i| format!("pub fn c{i}() -> f64 {{ a::depth(1.0) }}\n")).collect();
    let (repo, base, head) = Repo::new("many", &[(LIB, lib("z")), ("crates/b/src/use.rs", calls)], &[(LIB, lib("z + 1.0"))]);
    let page = readers(&repo, &base, &head, &Err("none".into()));
    assert!(page.contains("; 291 more places left out"), "{page}");
    assert!(page.lines().count() <= PAGE);
}

#[test]
fn a_name_that_many_items_have_gets_a_count_and_not_a_list() {
    let many: String = (0..12).map(|i| format!("mod m{i} {{\n    pub fn depth() {{}}\n}}\n")).collect();
    let calls = many + "fn x() {\n    m1::depth();\n}\n";
    let (repo, base, head) = Repo::new("shared", &[(LIB, lib("z")), ("crates/b/src/use.rs", calls)], &[(LIB, lib("z + 1.0"))]);
    let page = readers(&repo, &base, &head, &Err("none".into()));
    assert!(page.contains("- `depth` (12 other definitions have this name) - 2 more places left out"), "{page}");
}

#[test]
fn a_private_function_has_no_reader_in_a_different_crate() {
    let (repo, base, head) = Repo::new(
        "private",
        &[(LIB, "fn depth() {\n    one()\n}\n".into()), ("crates/b/src/use.rs", "fn x() {\n    depth()\n}\n".into())],
        &[(LIB, "fn depth() {\n    two()\n}\n".into())],
    );
    let page = readers(&repo, &base, &head, &Err("none".into()));
    assert!(page.contains("No place found outside the diff (a macro can hide one): `depth`"), "{page}");
}

#[test]
fn a_generator_without_a_salt_says_so() {
    let file = |p: &str| FileDiff { path: p.into(), old: p.into(), added: true, ..FileDiff::default() };
    let first = |files: &[FileDiff]| {
        let l = saved(files).lines[0].clone();
        (l.contains("`app/src/operation`): yes"), l.ends_with("of the stamp: yes"))
    };
    let generator = file("crates/motion/src/machining2d/a.rs");
    assert_eq!(first(std::slice::from_ref(&generator)), (true, false));
    assert_eq!(first(&[generator, file("crates/app/src/operation/stamp_1.rs")]), (true, true));
    assert_eq!(first(&[file("crates/motion/src/a_tests.rs")]), (false, false), "a test is no generator");
}

#[test]
fn a_page_with_too_much_text_keeps_its_limit_and_says_what_it_cut() {
    let sections: Vec<Section> = (0..7)
        .map(|i| {
            let mut s = Section::new("s", 25, i);
            (0..500).for_each(|n| s.push(n.to_string()));
            s
        })
        .collect();
    let page = render("t", &sections);
    assert_eq!(page.lines().count(), PAGE);
    assert_eq!(page.matches("more lines of this part are left out").count(), 7);
}

#[test]
fn foreign_text_is_one_quoted_line_with_no_html() {
    let q = quote("<!-- x --><details>\n# Head\r\n![p](http://x)\u{202e}");
    assert_eq!(q, "> &lt;!-- x -->&lt;details> # Head  &#33;[p](http://x)");
}

/// GitHub's answers for a PR with this head; the text of the PR is hostile.
pub(super) fn answers(base: &str, head: &str, args: &[&str]) -> Result<String, String> {
    let all = args.join(" ");
    if all.contains("closingIssuesReferences") {
        return Ok(format!(
            r#"{{"data":{{"repository":{{"pullRequest":{{"number":7,"isDraft":false,"state":"OPEN","createdAt":"2026-12-01T00:00:00Z","headRefOid":"{head}","body":"Fixes #5","author":{{"login":"x"}},"closingIssuesReferences":{{"totalCount":0,"nodes":[]}},"commits":{{"totalCount":0,"nodes":[]}},"reviews":{{"totalCount":0,"nodes":[]}},"comments":{{"totalCount":0,"nodes":[]}},"files":{{"totalCount":1,"nodes":[{{"path":"{LIB}"}}]}}}}}}}}}}"#
        ));
    }
    match args {
        // Only fields of the REST answer: gh 2.46 refuses `baseRefOid` in `gh pr view --json`.
        ["api", "repos/o/r/pulls/7"] => Ok(format!(r##"{{"title":"# Title <script>","state":"open","draft":false,"merged":false,"base":{{"ref":"main","sha":"{base}"}}}}"##)),
        ["issue", ..] => Ok(r###"{"title":"The issue","body":"## Expected\n<b>good</b>\n# Not a heading of the page"}"###.into()),
        _ => Err("offline".into()),
    }
}

pub(super) fn args() -> Args {
    parse(&["7".into(), "--repo".into(), "o/r".into()]).unwrap()
}

#[test]
fn a_head_that_nobody_can_read_gives_an_error_and_no_page() {
    let (repo, base, _) = two_callers("nohead");
    let head = "1234567890123456789012345678901234567890";
    let e = brief(&repo.0, &args(), &|a| answers(&base, head, a)).unwrap_err();
    assert!(e.contains(head) && e.contains("no page"), "{e}");
}

#[test]
fn the_page_quotes_the_text_of_the_pr_and_what_it_cannot_read_is_not_known() {
    let (repo, base, head) = two_callers("page");
    let page = brief(&repo.0, &args(), &|a| answers(&base, &head, a)).unwrap();
    assert!(page.contains(&format!("Head: `{head}`")), "{page}");
    assert!(page.contains("> # Title &lt;script>"), "{page}");
    assert!(page.contains("> Expected: &lt;b>good&lt;/b>"), "{page}");
    assert!(page.lines().filter(|l| l.starts_with("# ")).count() == 1, "{page}");
    assert!(page.contains("Counted review: not known"), "{page}");
    assert!(page.contains("Level: not known. Normal by the paths, but NOT READ, so the level can be higher: the `P1` label of 1 linked issues"), "{page}");
    assert!(page.contains("Not known: the reviews"), "{page}");
    assert!(page.contains("Area cards: not known ("), "{page}");
    assert!(page.contains(&format!("Tool: `{head}`")), "{page}");
    assert!(page.lines().count() <= PAGE);
}

#[test]
fn the_tool_line_says_how_far_the_checkout_is_behind_main() {
    let (repo, base, head) = two_callers("behind");
    git(&repo.0, &["update-ref", "refs/remotes/origin/main", &head]);
    git(&repo.0, &["checkout", "-q", "--detach", &base]);
    let line = super::tool(&repo.0, "origin", true);
    assert_eq!(line, format!("Tool: `{base}`, 1 commit(s) BEHIND `origin/main`"));
}

#[test]
fn the_state_and_the_base_come_from_rest_and_no_call_asks_for_a_field_that_an_old_gh_refuses() {
    let (repo, base, head) = two_callers("oldgh");
    let gh = |a: &[&str]| if a.join(" ").contains("baseRefOid") { Err("Unknown JSON field: \"baseRefOid\"".into()) } else { answers(&base, &head, a) };
    let page = brief(&repo.0, &args(), &gh).unwrap();
    assert!(page.contains(&format!("Merge base: `{base}` with `main`. State: open.")), "{page}");
}

fn ready(closing: &[u32], body: &str) -> ReadyPr {
    let raw = answers("b", "1234567890123456789012345678901234567890", &["closingIssuesReferences"]).unwrap();
    let pr = parse_pr(&raw, "o", "r", 7, true, &|_: &[&str]| Err("offline".into())).unwrap().unwrap();
    ReadyPr { closing_issues: closing.to_vec(), body: body.into(), ..pr }
}

#[test]
fn each_linked_issue_is_read_or_named_as_not_read() {
    let (read, rest) = issue_numbers(&ready(&[11, 12, 13, 14, 15, 16], "Fixes #17"));
    assert_eq!((read.len(), rest.len()), (5, 2), "{read:?} {rest:?}");
    let found = issues(&|_| Ok(r#"{"title":"T","body":"Expected: a\nb\nc\nd"}"#.into()), "o/r", &read).unwrap();
    let lines = promises(&Ok(found), &rest, &[]);
    assert!(lines.len() <= 10, "{lines:?}");
    let text = lines.join("\n");
    for n in 11..=17 {
        assert!(text.contains(&format!("#{n}")), "#{n} is lost: {text}");
    }
    assert!(text.starts_with("Not read: 2 more linked issues"), "{text}");
    assert!(text.contains("its text is not shown"), "{text}");
}

#[test]
fn an_issue_without_a_done_means_says_how_much_of_it_is_left_out() {
    let body: String = (0..30).map(|i| format!("line {i}\n")).collect();
    let lines = promises(&Ok(vec![Issue { number: 1, title: "T".into(), body, comments: Some(0) }]), &[], &[]);
    assert!(lines.last().unwrap().contains("22 more lines of this part are left out"), "{lines:?}");
}

/// Review threads as GitHub gives them: (resolved, all comments of the thread, the bodies that this read got).
fn threads(all: &[(bool, usize, &[&str])]) -> String {
    let thread = |(resolved, total, bodies): &(bool, usize, &[&str])| {
        let nodes: Vec<String> = bodies.iter().map(|b| format!(r#"{{"body":"{b}","url":"u","author":{{"login":"x"}},"originalCommit":{{"oid":"h"}}}}"#)).collect();
        format!(r#"{{"isResolved":{resolved},"path":"a.rs","line":3,"originalLine":3,"comments":{{"totalCount":{total},"nodes":[{}]}}}}"#, nodes.join(","))
    };
    let nodes: Vec<String> = all.iter().map(thread).collect();
    format!(r#"{{"data":{{"repository":{{"pullRequest":{{"reviewThreads":{{"totalCount":{},"nodes":[{}]}}}}}}}}}}"#, nodes.len() + 3, nodes.join(","))
}

#[test]
fn each_finding_of_each_comment_is_there_and_what_the_read_left_out_has_a_number() {
    let two: &[&str] = &["BLOCKER: first\\nwhy\\nSHOULD-FIX: second", "BLOCKER: in a reply"];
    let answer = threads(&[(false, 2, two), (true, 1, &["BLOCKER: old"]), (false, 104, &["no finding"])]);
    let gh = |a: &[&str]| match a {
        ["api", "graphql", ..] => Ok(answer.clone()),
        ["api", path, ..] if path.ends_with("/reviews") => Ok("{\"body\":\"BLOCKER: r1\\nBLOCKER: r2\",\"url\":\"u\",\"login\":\"x\"}\n{broken\n".into()),
        _ => Ok(String::new()),
    };
    let f = findings(&gh, "o/r", 7);
    let open: Vec<&str> = f.open.iter().map(|x| x.text.as_str()).collect();
    assert_eq!(open, ["BLOCKER: first", "SHOULD-FIX: second", "BLOCKER: in a reply", "BLOCKER: r1", "BLOCKER: r2"]);
    assert_eq!(f.resolved, 1);
    assert_eq!(f.not_read, ["3 threads of inline comments", "103 replies in long threads of inline comments", "1 of the reviews (bad JSON)"]);
}

/// The answer for a PR whose lists GitHub cut off: (the count, the numbers) of the closing issues, and the same of the commits.
fn cut_off(closing: (usize, usize), commits: (usize, usize)) -> ReadyPr {
    let issues: Vec<String> = (1..=closing.1).map(|n| format!(r#"{{"number":{n}}}"#)).collect();
    let log: Vec<String> = (0..commits.1).map(|_| r#"{"commit":{"message":"work","oid":"o"}}"#.to_string()).collect();
    let none = r#"{"totalCount":0,"nodes":[]}"#;
    let raw = format!(
        r#"{{"data":{{"repository":{{"pullRequest":{{"isDraft":false,"state":"OPEN","headRefOid":"h","body":"","closingIssuesReferences":{{"totalCount":{},"nodes":[{}]}},"commits":{{"totalCount":{},"nodes":[{}]}},"files":{none},"reviews":{none},"comments":{none}}}}}}}}}"#,
        closing.0, issues.join(","), commits.0, log.join(",")
    );
    parse_pr(&raw, "o", "r", 7, true, &|_: &[&str]| Err("offline".into())).unwrap().unwrap()
}

#[test]
fn a_list_that_github_cuts_off_is_on_the_page_and_no_absence_is_claimed() {
    let page = |pr: &ReadyPr| {
        let (read, rest) = issue_numbers(pr);
        let found = issues(&|_| Ok(r#"{"title":"T","body":"Expected: a"}"#.into()), "o/r", &read);
        promises(&found, &rest, &pr.unread).join("\n")
    };
    let text = page(&cut_off((51, 50), (1, 1)));
    assert!(text.contains("1 issues that the PR closes") && text.contains("Not read: 45 more linked issues"), "{text}");
    let pr = cut_off((0, 0), (101, 100));
    let text = page(&pr);
    assert!(text.contains("1 commits (their messages can name more issues)"), "{text}");
    assert!(!text.contains("The PR names no issue"), "{text}");
    let level = super::github::level(&|_| Err("offline".into()), "o/r", &pr, &[]).text;
    assert!(level.contains("NOT READ, so the level can be higher: 1 commits"), "{level}");
    let text = page(&cut_off((0, 0), (1, 1)));
    assert!(text.ends_with("The PR names no issue.") && !text.contains("Not read"), "{text}");
}

#[test]
fn a_list_with_no_count_is_not_known_and_not_complete() {
    let doc = crate::json::parse(r#"{"nodes":[1,2]}"#).unwrap();
    let (items, missing) = read_list(Some(&doc));
    assert_eq!((items.len(), missing(0)), (2, None));
    assert_eq!(left_out("commits", missing(0)).as_deref(), Some("an unknown number of commits"));
}

/// Each list of each query names its count, so a new one cannot forget it. The pages after the first (`after:`) use the
/// count of the first.
#[test]
fn every_list_of_every_query_asks_for_its_count() {
    let re = regex::Regex::new(r"(\w+)\((?:first|last): ?\d+([^)]*)\) \{+ ?(\w+)").unwrap();
    let mut lists = Vec::new();
    for source in [include_str!("github.rs"), include_str!("../reviewed_heads_graphql.rs")] {
        for c in re.captures_iter(source).filter(|c| !c[2].contains("after")) {
            assert_eq!(&c[3], "totalCount", "the list `{}` has no count", &c[1]);
            lists.push(c[1].to_string());
        }
    }
    assert_eq!(lists, ["reviewThreads", "comments", "closingIssuesReferences", "commits", "files", "reviews", "comments"]);
    let sum: usize = [super::github::THREADS, crate::reviewed_heads_graphql::PR_QUERY].iter().map(|q| q.matches("first:").count() + q.matches("last:").count()).sum();
    assert_eq!(sum, lists.len(), "a list is written in a form that this test does not see");
}
