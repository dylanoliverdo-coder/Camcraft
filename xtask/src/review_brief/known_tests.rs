//! Pins that each "yes", "no" and "none" of `review-brief` (#9750) comes from the diff of the printed head and from
//! reads that succeeded, and that the line says "not known" when they did not (review 6542175170 of #9763).
//! Provenance: the findings of that review; our own code.

use super::facts::{Code, saved};
use super::items::parse_diff;
use super::page::{none, render};
use super::tests::{LIB, Repo, answers, args, git, lib, readers};
use super::{Args, brief};

const USE: &str = "crates/b/src/use.rs";

fn no_graph() -> Result<super::graph::Graph, String> {
    Err("none".into())
}

#[test]
fn a_none_with_something_not_read_is_not_known() {
    assert_eq!(none("Decisions", "no file.", &[]), "Decisions: no file.");
    let text = none("Decisions", "no file.", &["2 commits".into()]);
    assert_eq!(text, "Decisions: not known. Nothing found in the part that was read. NOT READ: 2 commits");
}

#[test]
fn a_function_that_moved_to_a_different_file_keeps_its_callers_on_the_page() {
    let caller = "//! Use.\npub fn far() -> f64 {\n    a::depth(2.0)\n}\n";
    let moved = "pub fn depth(z: f64) -> f64 {\n    z + 1.0\n}\npub fn fresh() {}\n";
    let left = "//! Lib.\n\npub use depth::depth;\n\nfn near() -> f64 {\n    depth(1.0)\n}\n";
    let (repo, base, head) = Repo::new("moved", &[(LIB, lib("z")), (USE, caller.into())], &[(LIB, left.into()), ("crates/a/src/depth.rs", moved.into())]);
    let page = readers(&repo, &base, &head, &no_graph());
    assert!(page.contains("NEW (moved? `crates/a/src/lib.rs` loses an item with this name)"), "{page}");
    assert!(page.contains("- `depth` - by name only: `crates/a/src/lib.rs:6`, `crates/b/src/use.rs:3`"), "{page}");
    assert!(page.contains("1 new items were not searched") && !page.contains("only the diff can use"), "{page}");
}

#[test]
fn a_field_that_a_pattern_reads_and_a_renamed_import_are_not_lost() {
    let cut = |t: &str| format!("pub struct Cut {{\n    pub feed: {t},\n}}\n");
    let reader = "use a::Cut;\nfn far(c: Cut) {\n    let Cut { feed } = c;\n}\n";
    let (repo, base, head) = Repo::new("pattern", &[(LIB, cut("f32")), (USE, reader.into())], &[(LIB, cut("f64"))]);
    let page = readers(&repo, &base, &head, &no_graph());
    assert!(page.contains("`Cut::feed` (1 lines have the name in a different form, read them: `crates/b/src/use.rs:3`)"), "{page}");

    let alias = "use a::depth as d;\npub fn far() -> f64 {\n    d(2.0)\n}\n";
    let (repo, base, head) = Repo::new("alias", &[(LIB, lib("z")), (USE, alias.into())], &[(LIB, lib("z + 1.0"))]);
    let page = readers(&repo, &base, &head, &no_graph());
    assert!(page.contains("`crates/b/src/use.rs:1`"), "{page}");
}

#[test]
fn an_issue_that_nobody_could_read_gives_no_statement_about_decisions() {
    let (repo, base, head) = Repo::new("issue", &[(LIB, lib("z"))], &[(LIB, lib("z + 1.0"))]);
    let page = |issue: Result<&str, &str>| {
        let gh = |a: &[&str]| if a[0] == "issue" { issue.map(str::to_string).map_err(str::to_string) } else { answers(&base, &head, a) };
        brief(&repo.0, &args(), &gh).unwrap()
    };
    let read = page(Ok(r#"{"title":"T","body":"see docs/decisions/5-x.md","comments":[{},{}]}"#));
    assert!(read.contains("`docs/decisions/5-x.md`"), "{read}");
    assert!(read.contains("> #5 T - 2 comments, NOT READ"), "{read}");
    let none = page(Ok(r#"{"title":"T","body":"b","comments":[]}"#));
    assert!(none.contains("Decisions: the diff, the text of the PR and the text of its issues name no file"), "{none}");
    let failed = page(Err("HTTP 502"));
    assert!(failed.contains("Decisions: not known.") && failed.contains("NOT READ: the linked issues (HTTP 502)"), "{failed}");
    assert!(!failed.contains("name no file"), "{failed}");
}

#[test]
fn only_a_line_that_defines_the_version_with_a_new_value_in_its_own_file_counts() {
    let diff = |path: &str, lines: &str| {
        let n = |c: char| lines.lines().filter(|l| l.starts_with(c)).count();
        let motion = "diff --git a/crates/motion/src/a.rs b/crates/motion/src/a.rs\n@@ -1 +1 @@\n-a\n+b\n";
        parse_diff(&format!("{motion}diff --git a/{path} b/{path}\n@@ -1,{} +1,{} @@\n{lines}\n", n('-'), n('+')))
    };
    let said = |path: &str, lines: &str| {
        let s = saved(&diff(path, lines)).lines.join("\n");
        assert_eq!(s.contains("`GENERATOR_OUTPUT_VERSION`: no"), s.contains("Ask: does a path"), "{s}");
        s.contains("`GENERATOR_OUTPUT_VERSION`: yes")
    };
    let stamp = "crates/app/src/operation/stamp.rs";
    assert!(said(stamp, "-pub const GENERATOR_OUTPUT_VERSION: u64 = 8;\n+pub const GENERATOR_OUTPUT_VERSION: u64 = 9;"));
    assert!(!said(stamp, "-pub const GENERATOR_OUTPUT_VERSION: u64 = 8;\n+pub(crate) const GENERATOR_OUTPUT_VERSION: u64 = 8;"));
    assert!(!said(stamp, "+// const GENERATOR_OUTPUT_VERSION: u64 = 9;"));
    assert!(!said("xtask/src/a.rs", "+    x |= body.contains(\"const GENERATOR_OUTPUT_VERSION\");"));
    assert!(!said("docs/a.md", "+const GENERATOR_OUTPUT_VERSION: u64 = 9;"));
}

/// GitHub's file list is the one of the newest head, which takes the change of the generator out again.
#[test]
fn the_level_of_an_earlier_head_comes_from_its_own_diff() {
    let motion = "crates/motion/src/x.rs";
    let (repo, base, earlier) = Repo::new("heads", &[(motion, lib("z")), (LIB, lib("z"))], &[(motion, lib("z + 1.0"))]);
    std::fs::write(repo.0.join(motion), lib("z")).unwrap();
    std::fs::write(repo.0.join(LIB), lib("z + 2.0")).unwrap();
    git(&repo.0, &["commit", "-q", "-a", "-m", "c"]);
    let newest = git(&repo.0, &["rev-parse", "HEAD"]);
    let page = |head: Option<String>| brief(&repo.0, &Args { head, ..args() }, &|a| answers(&base, &newest, a)).unwrap();
    let old = page(Some(earlier));
    assert!(old.contains("Level: safety floor (by the paths). One or two counted reviews: not known."), "{old}");
    let new = page(None);
    assert!(new.contains("Level: not known. Normal by the paths, but NOT READ"), "{new}");
}

#[test]
fn an_open_pr_is_compared_with_its_base_branch_as_it_is_now() {
    let (repo, old_base, below) = Repo::new("stacked", &[(LIB, lib("z")), (USE, "fn a() {}\n".into())], &[(LIB, lib("z + 1.0"))]);
    git(&repo.0, &["checkout", "-q", "-b", "work"]);
    std::fs::write(repo.0.join(USE), "fn a() { b() }\n").unwrap();
    git(&repo.0, &["commit", "-q", "-a", "-m", "c"]);
    let head = git(&repo.0, &["rev-parse", "HEAD"]);
    let page = || brief(&repo.0, &args(), &|a| answers(&old_base, &head, a)).unwrap();
    let no_remote = page();
    assert!(no_remote.contains("The fetch of the base branch failed") && no_remote.contains("Size: 2 files"), "{no_remote}");
    git(&repo.0, &["remote", "add", "origin", &repo.0.to_string_lossy()]);
    let now = page();
    assert!(now.contains(&format!("Merge base: `{below}` with `main`")) && now.contains("Size: 1 files"), "{now}");
    assert!(now.contains(&format!("GitHub compares with the older merge base `{old_base}`, 2 files")), "{now}");
}

#[test]
fn a_file_that_git_cannot_show_gives_no_statement_about_its_functions_and_tests() {
    let (repo, base, head) = Repo::new("show", &[(LIB, lib("z"))], &[(LIB, lib("z + 1.0"))]);
    let run = |a: &[&str]| if a[0] == "show" { Err("broken".into()) } else { crate::exec::git(&repo.0, a) };
    let code = Code::read(&run, &base, &head).unwrap();
    let (functions, _) = code.functions(&no_graph());
    let page = render("t", &[functions, code.tests(&repo.0)]);
    assert!(page.contains("Not known for files that git could not show: `crates/a/src/lib.rs`"), "{page}");
    assert!(page.contains("Test functions: not known.") && !page.contains("removes no `#[test]`"), "{page}");
}

#[test]
fn a_head_that_this_clone_does_not_have_is_no_proof_that_there_is_no_finding() {
    let (repo, base, head) = Repo::new("lost", &[(LIB, lib("z"))], &[(LIB, lib("z + 1.0"))]);
    let gone = "1234567890123456789012345678901234567890";
    let gh = |a: &[&str]| match a {
        ["api", p, ..] if p.ends_with("/reviews") => Ok(format!("{{\"body\":\"<!-- pr-reviewer: {gone} -->\\nBLOCKER: x\",\"url\":\"u\",\"login\":\"x\"}}\n")),
        ["api", p, ..] if p.ends_with("/comments") => Ok(String::new()),
        _ => answers(&base, &head, a),
    };
    let page = brief(&repo.0, &Args { head: Some(head.clone()), ..args() }, &gh).unwrap();
    assert!(page.contains("1 findings on heads that this clone does not have"), "{page}");
    assert!(!page.contains("no BLOCKER and no SHOULD-FIX"), "{page}");
}

/// GitHub's answers with one complete `Level: normal` review on `reviewed`, and an issue that is not `P1`.
fn reviewed(base: &str, newest: &str, reviewed: &str, a: &[&str]) -> Result<String, String> {
    let body = format!("<!-- pr-reviewer: {reviewed} -->\\nAgent: r1 · x\\nLevel: normal\\n| a | b |\\n|---|---|\\n| c | d |");
    let record = format!(r#""reviews":{{"totalCount":1,"nodes":[{{"author":{{"login":"x"}},"submittedAt":"2026-12-02T00:00:00Z","body":"{body}"}}]}}"#);
    let all = a.join(" ");
    if all.contains("closingIssuesReferences") {
        return Ok(answers(base, newest, a)?.replace(r#""reviews":{"totalCount":0,"nodes":[]}"#, &record).replace(r#""login":"x"},"closing"#, r#""login":"y"},"closing"#));
    }
    match a {
        ["api", p, ..] if p.ends_with("/collaborators") => Ok("x\ny\n".into()),
        ["api", p, ..] if p.ends_with("/events") => Ok(String::new()),
        ["pr", "view", "5253", ..] => Ok("2026-01-01T00:00:00Z".into()),
        _ => answers(base, newest, a),
    }
}

/// The first commit after the base changes `first`, the next one `second`: (the repository, base, earlier, newest).
fn two_heads(name: &str, first: (&str, &str), second: &[(&str, &str)]) -> (Repo, String, String, String) {
    let motion = "crates/motion/src/x.rs";
    let (repo, base, earlier) = Repo::new(name, &[(motion, lib("z")), (LIB, lib("z"))], &[(first.0, lib(first.1))]);
    for (path, body) in second {
        std::fs::write(repo.0.join(path), lib(body)).unwrap();
    }
    git(&repo.0, &["commit", "-q", "-a", "-m", "c"]);
    let newest = git(&repo.0, &["rev-parse", "HEAD"]);
    (repo, base, earlier, newest)
}

#[test]
fn a_review_is_judged_by_the_files_of_its_own_head() {
    let motion = "crates/motion/src/x.rs";
    let page = |r: &(Repo, String, String, String), head: Option<&String>| {
        let gh = |a: &[&str]| reviewed(&r.1, &r.3, &r.2, a);
        brief(&r.0.0, &Args { head: head.cloned(), ..args() }, &gh).unwrap()
    };
    // The review of a normal head stays counted when a later commit changes the generator.
    let r = two_heads("later", (LIB, "z + 1.0"), &[(motion, "z + 1.0")]);
    let counted = format!("Last counted review: head `{}` by r1", r.2);
    for head in [None, Some(&r.2)] {
        let text = page(&r, head);
        assert!(text.contains(&counted), "{text}");
    }
    // A normal review of a head that changes the generator does not count, also when a later commit takes the change out.
    let r = two_heads("taken-out", (motion, "z + 1.0"), &[(motion, "z"), (LIB, "z + 2.0")]);
    for head in [None, Some(&r.2)] {
        let text = page(&r, head);
        assert!(text.contains("Counted review: none that counts for this head or a head before it."), "{text}");
        assert!(!text.contains("Last counted review"), "{text}");
    }
}

#[test]
fn a_reviewed_head_that_git_cannot_read_is_no_proof_that_no_review_counts() {
    let r = two_heads("unread", (LIB, "z + 1.0"), &[(LIB, "z + 2.0")]);
    let gone = "1234567890123456789012345678901234567890";
    let text = brief(&r.0.0, &args(), &|a| reviewed(&r.1, &r.3, gone, a)).unwrap();
    assert!(text.contains("Counted review: not known.") && text.contains("1 reviewed heads that git could not read"), "{text}");
}

#[test]
fn a_removed_item_and_a_macro_do_not_hide_their_readers() {
    let with = "pub trait T {\n    fn depth(&self) {}\n}\npub struct S;\nimpl T for S {\n    fn depth(&self) {\n        one()\n    }\n}\n";
    let without = "pub trait T {\n    fn depth(&self) {}\n}\npub struct S;\nimpl T for S {\n}\n";
    let (repo, base, head) = Repo::new("removed", &[(LIB, with.into())], &[(LIB, without.into())]);
    let page = readers(&repo, &base, &head, &no_graph());
    assert!(page.contains("`S::depth` REMOVED") && page.contains("1 removed names were not searched"), "{page}");

    let tr = |v: &str| format!("#[macro_export]\nmacro_rules! tr {{\n    () => {{ {v} }};\n}}\n");
    let (repo, base, head) = Repo::new("macro", &[(LIB, tr("1")), (USE, "fn a() -> i32 {\n    a::tr!()\n}\n".into())], &[(LIB, tr("2"))]);
    let page = readers(&repo, &base, &head, &no_graph());
    assert!(page.contains("- `tr` - by name only: `crates/b/src/use.rs:2`"), "{page}");
}

#[test]
fn resolved_findings_have_a_number_with_an_earlier_head_too() {
    let (repo, base, head) = Repo::new("resolved", &[(LIB, lib("z"))], &[(LIB, lib("z + 1.0"))]);
    let thread = r#"{"data":{"repository":{"pullRequest":{"reviewThreads":{"totalCount":1,"nodes":[{"isResolved":true,"path":"a.rs","line":1,"comments":{"totalCount":1,"nodes":[{"body":"BLOCKER: old","url":"u","author":{"login":"x"},"originalCommit":{"oid":"h"}}]}}]}}}}}"#;
    let gh = |a: &[&str]| match a {
        ["api", "graphql", ..] if a.join(" ").contains("reviewThreads") => Ok(thread.to_string()),
        ["api", p, ..] if p.ends_with("/reviews") || p.ends_with("/comments") => Ok(String::new()),
        _ => answers(&base, &head, a),
    };
    let page = brief(&repo.0, &Args { head: Some(head.clone()), ..args() }, &gh).unwrap();
    assert!(page.contains("1 inline findings are in resolved threads, on any head."), "{page}");
}
