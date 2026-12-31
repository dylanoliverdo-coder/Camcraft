//! Unit pins for `cargo xtask release-notes` parsing, formatting and `gh` contracts (#5346).
//! Provenance: our own release law (docs/process/release.md, .claude/skills/release-cut/SKILL.md).

use std::collections::{BTreeMap, BTreeSet};

use crate::release_notes::{fetch_known_issues, fetch_merged_prs, parse, PR_JSON_FIELDS};
use crate::release_notes_fmt::{
    build_changelog_rows, extract_changelog_line, extract_issue_refs, header_version, is_breaking,
    parse_merge_pr_number, render_release_notes_section, update_changelog, update_release_notes,
    ChangelogEntry, KnownIssue, MergedCommit, NotesInput, PrMeta,
};
use crate::release_notes_range::{pick_from_tag, version_key};

#[test]
fn parses_merge_pr_numbers_and_changelog_lines() {
    assert_eq!(parse_merge_pr_number("Merge pull request #5456 from mkinney/issue/5443"), Some(5456));
    assert_eq!(parse_merge_pr_number("Merge branch 'main'"), None);

    assert_eq!(
        extract_changelog_line("Summary\nChangelog: Fixed the rapid height.\nFixes #100\n"),
        Some(ChangelogEntry::Text("Fixed the rapid height.".into()))
    );
    assert_eq!(
        extract_changelog_line("Changelog: none\n"),
        Some(ChangelogEntry::None)
    );
    assert_eq!(
        extract_changelog_line("Changelog: none (internal refactor only)\n"),
        Some(ChangelogEntry::None)
    );
    assert_eq!(extract_changelog_line("No changelog line here.\n"), None);
    assert_eq!(
        extract_issue_refs("Refs #20\nFixes #10\nclosed #30, Resolve: #40. Prefix #50, fixes 60\n"),
        vec![10, 20, 30, 40]
    );
    assert!(is_breaking("feat!: bump format", ""));
    assert!(is_breaking("feat: something", "BREAKING CHANGE: old files refused"));
    assert!(!is_breaking("fix(post): minor", "no breaking"));
}

#[test]
fn builds_changelog_rows_with_fallback_and_none_omission() {
    let commits = vec![
        MergedCommit {
            sha: "aaa111111".into(),
            date: "2026-12-04".into(),
            pr: 501,
            subject: "Merge pull request #501 from user/feat".into(),
        },
        MergedCommit {
            sha: "bbb222222".into(),
            date: "2026-12-04".into(),
            pr: 502,
            subject: "Merge pull request #502 from user/docs".into(),
        },
        MergedCommit {
            sha: "ccc333333".into(),
            date: "2026-12-03".into(),
            pr: 503,
            subject: "Merge pull request #503 from user/no-line".into(),
        },
    ];
    let mut prs = BTreeMap::new();
    prs.insert(
        501,
        PrMeta {
            number: 501,
            title: "feat(post): support fanuc".into(),
            body: "Changelog: Added Fanuc mode.\nFixes #99\n".into(),
        },
    );
    prs.insert(
        502,
        PrMeta {
            number: 502,
            title: "docs: update guide".into(),
            body: "Changelog: none\n".into(),
        },
    );
    prs.insert(
        503,
        PrMeta {
            number: 503,
            title: "fix(ui): minor tweak".into(),
            body: "Body without changelog line.\nRefs #88\n".into(),
        },
    );

    let known = vec![KnownIssue {
        number: 400,
        priority: "P1",
        title: "Cutter gouges wall".into(),
    }];
    let input = NotesInput {
        version: "0.30.0",
        from: "v0.29.0",
        date: "2026-12-04",
        cut_line: "2026-12-04T07:00Z",
        commits: &commits,
        prs: &prs,
        known_issues: &known,
        process_versions: Some(("180", "181")),
    };

    let rows = build_changelog_rows(&input);
    assert_eq!(
        rows,
        vec![
            "| aaa111111 | 2026-12-04 | Added Fanuc mode. (#99, PR #501) | 0.30.0 |",
            "| ccc333333 | 2026-12-03 | Merge pull request #503 from user/no-line (#88, PR #503) | 0.30.0 |",
        ]
    );

    let existing_cl = "# Changelog\n\n| Commit | Date | Change | Version |\n|---|---|---|---|\n| ddd444444 | 2026-12-02 | Prior unreleased row (PR #499) | Unreleased |\n| eee555555 | 2026-12-01 | Old shipped item (PR #400) | 0.29.0 |\n";
    let updated_cl = update_changelog(existing_cl, &rows, "0.30.0").expect("changelog");
    assert!(updated_cl.contains("| ddd444444 | 2026-12-02 | Prior unreleased row (PR #499) | 0.30.0 |"));
    assert!(!updated_cl.contains("| Unreleased |"));
    let updated_cl_again = update_changelog(&updated_cl, &rows, "0.30.0").expect("idempotent");
    assert_eq!(updated_cl, updated_cl_again);

    let section = render_release_notes_section(&input);
    assert!(section.contains("# CamCraft 0.30.0 (clean-room implementation)"));
    assert!(section.contains("3 pull request(s) merged since v0.29.0."));
    assert!(section.contains("- #400 (P1): Cutter gouges wall"));
    assert!(section.contains("`PROCESS_VERSION` went from 180 to 181"));

    let existing_rn = "# CamCraft 0.29.0 (clean-room implementation)\n\nOld notes.\n";
    let updated_rn = update_release_notes(existing_rn, "0.30.0", &section).expect("notes");
    assert!(updated_rn.starts_with("# CamCraft 0.30.0"));
    assert!(updated_rn.contains("\n---\n\n# CamCraft 0.29.0"));
    let updated_rn_again = update_release_notes(&updated_rn, "0.30.0", &section).expect("notes idempotent");
    assert_eq!(updated_rn, updated_rn_again);
}

#[test]
fn filters_cut_list_from_known_issues_and_fetches_missing_prs() {
    let mut cut_list = BTreeSet::new();
    cut_list.insert(101);
    let mut gh = |args: &[&str]| -> Result<String, String> {
        match (args.first().copied(), args.get(1).copied()) {
            (Some("issue"), Some("list")) => Ok(r#"[
                {"number":101,"title":"Included in cut-list arg","labels":[{"name":"P1"}]},
                {"number":102,"title":"Included by cut-list label","labels":[{"name":"P2"},{"name":"cut-list"}]},
                {"number":103,"title":"Open P2","labels":[{"name":"P2"}]},
                {"number":104,"title":"Open P1","labels":[{"name":"P1"},{"name":"P2"}]}
            ]"#.into()),
            _ => Err(format!("unexpected gh args: {args:?}")),
        }
    };
    let known = fetch_known_issues("NeoTech/Camcraft", &cut_list, &mut gh).expect("known");
    assert_eq!(
        known,
        vec![
            KnownIssue { number: 104, priority: "P1", title: "Open P1".into() },
            KnownIssue { number: 103, priority: "P2", title: "Open P2".into() },
        ]
    );
}

/// Answers like gh 2.45 / 2.46: an unsupported `--json` field is refused, and only the two exact
/// argument lists of the PR metadata contract get a recorded answer.
fn strict_gh(calls: &mut Vec<Vec<String>>, args: &[&str]) -> Result<String, String> {
    calls.push(args.iter().map(|a| (*a).to_string()).collect());
    if args.iter().any(|a| a.contains("closingIssuesReferences")) {
        return Err("gh failed: Unknown JSON field: \"closingIssuesReferences\"".into());
    }
    const LIST: [&str; 10] =
        ["pr", "list", "-R", "NeoTech/Camcraft", "--state", "merged", "--limit", "500", "--json", "number,title,body"];
    const VIEW: [&str; 7] = ["pr", "view", "9", "-R", "NeoTech/Camcraft", "--json", "number,title,body"];
    if args == LIST {
        Ok(r#"[{"number":10,"title":"fix: one","body":"Changelog: One\nFixes #54"}]"#.into())
    } else if args == VIEW {
        Ok(r#"{"number":9,"title":"fix: old","body":"Changelog: Old\nCloses #55"}"#.into())
    } else {
        Err(format!("unexpected gh args: {args:?}"))
    }
}

#[test]
fn pr_metadata_calls_use_the_supported_gh_field_contract() {
    assert_eq!(PR_JSON_FIELDS, "number,title,body");
    let mut calls = Vec::new();
    let mut gh = |args: &[&str]| strict_gh(&mut calls, args);
    let prs = fetch_merged_prs("NeoTech/Camcraft", &[10, 9], &mut gh).expect("both paths work with gh 2.45");
    assert_eq!(prs.get(&10).expect("10").title, "fix: one");
    assert_eq!(extract_issue_refs(&prs.get(&10).expect("10").body), vec![54]);
    assert_eq!(extract_issue_refs(&prs.get(&9).expect("9").body), vec![55]);
    assert_eq!(calls.len(), 2, "one list call and one view fallback: {calls:?}");
}

#[test]
fn replaces_only_the_section_whose_complete_version_matches() {
    assert_eq!(header_version("# CamCraft 10.30.0 (clean-room implementation)"), Some("10.30.0"));
    assert_eq!(header_version("# CamCraft 0.30.0"), Some("0.30.0"));
    assert_eq!(header_version("CamCraft 0.30.0"), None);
    assert_eq!(header_version("# Notes for 0.30.0"), None);

    let existing = "# CamCraft 10.30.0 (clean-room implementation)\n\nSENTINEL ten-thirty.\n\n---\n\n# CamCraft 0.29.0 (clean-room implementation)\n\nOld notes.\n";
    let section = "# CamCraft 0.30.0 (clean-room implementation)\n\nReleased 2026-12-04.";
    let updated = update_release_notes(existing, "0.30.0", section).expect("notes");
    assert!(updated.starts_with("# CamCraft 0.30.0 (clean-room implementation)"), "{updated}");
    assert!(updated.contains("# CamCraft 10.30.0 (clean-room implementation)\n\nSENTINEL ten-thirty."), "{updated}");
    assert!(updated.contains("# CamCraft 0.29.0 (clean-room implementation)\n\nOld notes."), "{updated}");
    // A second run replaces its own section and still keeps both older sections.
    let again = update_release_notes(&updated, "0.30.0", section).expect("notes idempotent");
    assert_eq!(updated, again);
}

/// #9491: a second run for 0.33.0 replaced the text up to the first `---`, and 0.32.0 with it.
#[test]
fn a_replaced_section_takes_no_older_version_with_it() {
    let existing = "# CamCraft 0.33.0\n\nFirst run.\n\n# CamCraft 0.32.0\n\nOld notes.\n\n---\n\n# CamCraft 0.31.0\n\nOlder.\n";
    let section = "# CamCraft 0.33.0\n\nSecond run.";
    let why = update_release_notes(existing, "0.33.0", section).expect_err("0.32.0 would be lost");
    assert!(why.contains("line 5") && why.contains("'# CamCraft 0.32.0'"), "{why}");
    let mended = existing.replace("\n# CamCraft 0.32.0", "\n---\n\n# CamCraft 0.32.0");
    let updated = update_release_notes(&mended, "0.33.0", section).expect("notes");
    assert!(updated.contains("Second run.") && !updated.contains("First run.") && updated.contains("Old notes."), "{updated}");
}

#[test]
fn default_start_tag_is_the_newest_tag_older_than_the_release() {
    let tags = ["v0.27.0", "v0.29.0", "v0.9.0", "v0.28.0", "v0.10.0", "vnext.0.0", ""];
    assert_eq!(pick_from_tag(tags, "0.28.0"), Some("v0.27.0"));
    assert_eq!(pick_from_tag(tags, "0.30.0"), Some("v0.29.0"));
    assert_eq!(pick_from_tag(tags, "0.10.0"), Some("v0.9.0"));
    assert_eq!(pick_from_tag(tags, "0.9.0"), None);
    assert_eq!(version_key("v1.2.3"), Some((1, 2, 3)));
    assert_eq!(version_key("1.2"), None);
    assert_eq!(version_key("1.2.3.4"), None);
}

#[test]
fn cli_parser_rejects_bad_version_and_accepts_cut_list() {
    let args: Vec<String> = ["--version", "0.30.0", "--cut-list", "12,#34", "--dry-run"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let parsed = parse(&args).expect("parse");
    assert_eq!(parsed.version, "0.30.0");
    assert!(parsed.dry_run);
    assert_eq!(parsed.cut_list, BTreeSet::from([12, 34]));

    let bad: Vec<String> = ["--version", "0.30"].iter().map(|s| (*s).to_string()).collect();
    assert!(parse(&bad).is_err());
}
