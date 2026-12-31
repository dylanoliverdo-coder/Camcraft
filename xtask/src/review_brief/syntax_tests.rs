//! Pins what `review-brief` reads from a diff and from a source text (#9750): hunks, items and their spans, the
//! purpose line, the promise of an issue, the area cards and the graph.
//! Provenance: issue #9750; our own code.

use std::collections::HashSet;

use super::cards::{Card, card, card_lines};
use super::github::finding_lines;
use super::graph::{Edge, Graph};
use super::items::{FileDiff, Hunk, Item, Kind, items, parse_diff, touched};
use super::picture::{promise, purpose};

const SOURCE: &str = r#"//! A module.
use a::b;

/// Doc.
#[must_use]
pub fn outer<T: Into<[u8; 2]>>(
    a: [u8; 3],
) -> u8 {
    fn inner() -> char { '}' }
    let s = "{ not a brace";
    1
}

pub const LIST: &[(u8, &str)] = &[
    (1, "a"),
];

pub struct Tool {
    pub name: String,
    len: f64,
}

impl<T> From<T> for Tool {
    fn from(t: T) -> Tool {
        make(t)
    }
}

impl Tool {
    fn short(&self) -> bool {
        self.len < 1.0
    }
}
"#;

fn find<'a>(all: &'a [Item], title: &str) -> &'a Item {
    all.iter().find(|i| i.title() == title && i.kind != Kind::Impl).unwrap_or_else(|| panic!("no {title} in {all:#?}"))
}

#[test]
fn items_have_their_spans_owners_and_visibility() {
    let all = items(SOURCE);
    let span = |t: &str| (find(&all, t).start, find(&all, t).end, find(&all, t).public);
    assert_eq!(span("outer"), (4, 12, true));
    assert_eq!(span("LIST"), (14, 16, true));
    assert_eq!(span("Tool"), (18, 21, true));
    assert_eq!(span("Tool::name"), (19, 19, true));
    assert_eq!(span("Tool::from"), (24, 26, true), "a trait function is open to other crates");
    assert_eq!(span("Tool::short"), (30, 32, false));
}

#[test]
fn a_changed_line_gives_the_outermost_function_and_a_comment_gives_nothing() {
    let all = items(SOURCE);
    let names = |r: &[(usize, usize)]| touched(SOURCE, &all, r).iter().map(|&i| all[i].title()).collect::<Vec<_>>();
    assert_eq!(names(&[(9, 1)]), ["outer"], "a function in a function is its body");
    assert_eq!(names(&[(1, 5)]), ["outer"], "the attribute line belongs to the function");
    assert_eq!(names(&[(4, 1)]), Vec::<String>::new());
    assert_eq!(names(&[(19, 1), (31, 1)]), ["Tool::name", "Tool::short"]);
}

#[test]
fn a_diff_gives_files_hunks_and_renames_and_a_body_line_is_never_a_header() {
    let text = "diff --git a/x.rs b/x.rs\nindex 1..2 100644\n--- a/x.rs\n+++ b/x.rs\n@@ -3 +3,2 @@ fn a()\n-old\n+diff --git a/no b/no\n+@@ -1 +1 @@\n@@ -9,2 +10,0 @@\n-a\n-b\ndiff --git a/old.rs b/new.rs\nsimilarity index 100%\nrename from old.rs\nrename to new.rs\ndiff --git a/n.rs b/n.rs\nnew file mode 100644\n--- /dev/null\n+++ b/n.rs\n@@ -0,0 +1 @@\n+pub const GENERATOR_OUTPUT_VERSION: u64 = 9;\n";
    let d = parse_diff(text);
    assert_eq!(d.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["x.rs", "new.rs", "n.rs"]);
    assert_eq!(d[0].hunks.iter().map(|h| (h.old, h.new)).collect::<Vec<_>>(), [((3, 1), (3, 2)), ((9, 2), (10, 0))]);
    assert!(d[0].writes(4) && !d[0].writes(5) && !d[0].writes(10));
    assert!(d[1].only_moved() && d[1].old == "old.rs");
    assert!(d[2].added && d[2].version == [None, Some("9".into())] && d[0].version == [None, None]);
}

#[test]
fn the_purpose_is_the_first_paragraph_and_the_promise_is_expected_and_done_means() {
    assert_eq!(purpose("//! One\n//! two.\n//!\n//! Three.\nfn a() {}").as_deref(), Some("One two."));
    assert_eq!(purpose("fn a() {}\n//! no"), None);
    let body = "**What occurs:** bad\ntext\n\n**Expected:** good\nmore\n\n## Cause\nx\n## Done means\n- a pin\nAgent: x\nno\n";
    assert_eq!(promise(body), ["Expected: good", "more", "Done means: - a pin"]);
    assert_eq!(promise("text\nDone means:\n1. a\n2. b"), ["Done means: 1. a", "2. b"], "a plain line is a heading too");
}

#[test]
fn a_finding_is_a_line_that_starts_with_its_class() {
    let body = "Findings: 0 BLOCKER, 1 SHOULD-FIX\n- **BLOCKER:** `a.rs:1` bad\n### 2. BLOCKER candidate: x\n| 1 | BLOCKER |\n`SHOULD-FIX: b`\n2 BLOCKER, 1 NIT";
    assert_eq!(finding_lines(body), ["- **BLOCKER:** `a.rs:1` bad", "### 2. BLOCKER candidate: x", "`SHOULD-FIX: b`"]);
}

fn changed(path: &str, lines: usize) -> FileDiff {
    let hunks = vec![Hunk { old: (1, 0), new: (1, lines), header: String::new() }];
    FileDiff { path: path.into(), old: path.into(), hunks, ..FileDiff::default() }
}

fn area(name: &str, paths: &str) -> Card {
    card(name, &format!("# {name}\n**Paths:** {paths}\n**Overlap:** o-{name}\n**Promise:** p-{name}\n**Flow:** f1\nf2\n**Came back:**\n- fault one\n- fault two\n"))
}

fn areas() -> Vec<Card> {
    vec![
        area("2d", "`crates/motion/**`"),
        area("post", "`crates/post/**`,\n`assets/posts/**`, `assets/posts/*lathe*.cps`"),
        area("sim", "`crates/sim/**`"),
        area("turning", "`crates/motion/src/turning/**`, `assets/posts/*lathe*.cps`"),
    ]
}

/// The names of the cards that the lines print.
fn printed(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|l| l.strip_prefix("Area card **")?.split("**").next().map(str::to_string)).collect()
}

#[test]
fn a_diff_in_post_gives_the_post_card_and_two_areas_give_two_cards() {
    let post = card_lines(&[changed("crates/post/src/a/b.rs", 3)], &areas(), 20);
    assert_eq!(printed(&post), ["post"]);
    assert!(post.iter().any(|l| l == "**Promise:** p-post"), "{post:?}");
    assert!(!post.iter().any(|l| l.contains("Paths")), "{post:?}");
    let two = card_lines(&[changed("assets/posts/x.cps", 3), changed("crates/sim/src/a.rs", 9)], &areas(), 20);
    assert_eq!(printed(&two), ["sim", "post"], "the area with the most changed lines is first");
}

#[test]
fn the_longest_glob_wins_and_the_same_glob_gives_two_cards() {
    let of = |p: &str| printed(&card_lines(&[changed(p, 1)], &areas(), 30));
    assert_eq!(of("crates/motion/src/turning/a.rs"), ["turning"]);
    assert_eq!(of("crates/motion/src/a.rs"), ["2d"]);
    assert_eq!(of("assets/posts/my lathe.cps"), ["post", "turning"]);
    assert_eq!(of("assets/posts/sub/lathe.cps"), ["post"], "one star does not cross a folder");
}

#[test]
fn a_fourth_area_is_named_a_file_with_no_card_too_and_a_cut_card_keeps_its_promise_and_faults() {
    let files = [changed("crates/post/a.rs", 1), changed("crates/sim/a.rs", 9), changed("crates/motion/src/a.rs", 8), changed("crates/motion/src/turning/a.rs", 7), changed("crates/new/a.rs", 1)];
    let lines = card_lines(&files, &areas(), 17);
    assert_eq!(printed(&lines), ["sim", "2d", "turning"]);
    assert!(lines[0].contains("no card for this area: `crates/new`"), "{lines:?}");
    assert!(lines[1].contains("post (1 lines)"), "{lines:?}");
    for want in ["**Promise:** p-sim", "- fault one", "- fault two"] {
        assert!(lines.iter().any(|l| l == want), "{want} in {lines:#?}");
    }
    assert!(lines[2].contains("- 3 more lines of this card are left out"), "{lines:?}");
    assert!(lines.len() <= 17);
}

#[test]
fn the_graph_gives_extracted_and_inferred_calls_and_never_an_ambiguous_one() {
    let link = |from: &str, line: u32, conf: &str, rel: &str| format!(r#"{{"source":"{from}","target":"t","relation":"{rel}","confidence":"{conf}","source_file":"{from}.rs","source_location":"L{line}"}}"#);
    let text = format!(
        r#"{{"nodes":[{{"id":"t","label":"cut()","metadata":{{"x":"}}"}},"source_file":"a.rs"}},{{"id":"u","label":"cut()","source_file":"b.rs"}}],"links":[{},{},{},{}],"built_at_commit":"abc"}}"#,
        link("p", 3, "EXTRACTED", "calls"),
        link("q", 4, "INFERRED", "calls"),
        link("r", 5, "AMBIGUOUS", "calls"),
        link("s", 6, "EXTRACTED", "references"),
    );
    let g = Graph::parse(text).unwrap();
    assert_eq!(g.commit, "abc");
    let key = ("a.rs".to_string(), "cut".to_string());
    let got = g.callers(&HashSet::from([key.clone()]));
    let edge = |p: &str, line, sure| Edge { path: p.into(), line, sure };
    assert_eq!(got[&key], [edge("p.rs", 3, true), edge("q.rs", 4, false)]);
}
