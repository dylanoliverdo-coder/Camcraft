//! Provenance: issue #5346 (part 7 of #5153); pin `cargo xtask release-notes` against a
//! temporary git repo with recorded merged PRs, open P1/P2 issues, and a missing-`gh` error case.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    root: PathBuf,
    bin_dir: PathBuf,
}

impl Fixture {
    fn new(with_gh: bool) -> Self {
        let base = std::env::temp_dir().join(format!(
            "camcraft-release-notes-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let root = base.join("repo");
        let bin_dir = base.join("bin");
        fs::create_dir_all(root.join("xtask")).unwrap();
        fs::create_dir_all(root.join(".claude")).unwrap();
        fs::create_dir_all(&bin_dir).unwrap();

        fs::write(root.join(".claude/PROCESS_VERSION"), "180\n").unwrap();
        fs::write(
            root.join("CHANGELOG.md"),
            "# Changelog\n\n| Commit | Date | Change | Version |\n|---|---|---|---|\n| 0000001 | 2026-12-01 | Initial shipped feature (#1, PR #10) | 0.29.0 |\n",
        )
        .unwrap();
        fs::write(
            root.join("RELEASE_NOTES.md"),
            "# CamCraft 0.29.0 (clean-room implementation)\n\nReleased 2026-12-01.\n\n## Highlights\n- Prior release.\n",
        )
        .unwrap();

        let fx = Self { root, bin_dir };
        fx.git(&["init", "--quiet", "-b", "main"]);
        fx.git(&["add", "."]);
        fx.git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "-m",
            "base 0.29.0",
        ]);
        fx.git(&["tag", "v0.29.0"]);

        // Two PR branch merges after v0.29.0: PR #101 (with Changelog:), PR #102 (no Changelog:, falls back to subject).
        fx.merge_pr_branch("pr-101", "file_a.txt", "a\n", 101, "mkinney/fix-101");
        fs::write(fx.root.join(".claude/PROCESS_VERSION"), "181\n").unwrap();
        fx.git(&["add", ".claude/PROCESS_VERSION"]);
        fx.git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "-m",
            "bump process version",
        ]);
        fx.merge_pr_branch("pr-102", "file_b.txt", "b\n", 102, "mkinney/feat-102");

        if with_gh {
            let gh = fx.bin_dir.join("gh");
            fs::write(
                &gh,
                r#"#!/bin/sh
# Answers like gh 2.45 / 2.46: an unsupported --json field is refused, and only the exact
# recorded argument lists get an answer. PR 102 is outside the list, so `pr view` runs too.
case "$*" in
  *closingIssuesReferences*)
    printf 'Unknown JSON field: "closingIssuesReferences"\n' >&2
    exit 1
    ;;
  'pr list -R NeoTech/Camcraft --state merged --limit 500 --json number,title,body')
    cat <<'JSON'
[
  {"number":101,"title":"fix(post): guard coolant","body":"Summary.\nChangelog: Guard coolant before spindle start.\nFixes #42"}
]
JSON
    ;;
  'pr view 102 -R NeoTech/Camcraft --json number,title,body')
    cat <<'JSON'
{"number":102,"title":"feat(ui): new view","body":"Added new view without a changelog line.\nRefs #43"}
JSON
    ;;
  'issue list -R NeoTech/Camcraft --state open --search label:P1,P2 --limit 200 --json number,title,labels')
    cat <<'JSON'
[
  {"number":900,"title":"Excluded on cut list arg","labels":[{"name":"P1"}]},
  {"number":901,"title":"Excluded by label","labels":[{"name":"P2"},{"name":"cut-list"}]},
  {"number":902,"title":"Known P1 gouge","labels":[{"name":"P1"}]},
  {"number":903,"title":"Known P2 regression","labels":[{"name":"P2"}]}
]
JSON
    ;;
  *)
    printf 'unexpected gh invocation: %s\n' "$*" >&2
    exit 1
    ;;
esac
"#,
            )
            .unwrap();
            fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        }
        if !with_gh {
            let real_git = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .map(|d| d.join("git"))
                .find(|p| p.is_file())
                .expect("git on PATH");
            std::os::unix::fs::symlink(real_git, fx.bin_dir.join("git")).unwrap();
        }
        fx
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?} failed: {out:?}");
    }

    fn commit(&self, message: &str) {
        self.git(&["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "--quiet", "--allow-empty", "-m", message]);
    }

    /// Tags a root commit that shares no history with `main`.
    fn tag_unrelated_history(&self, tag: &str) {
        self.git(&["checkout", "--quiet", "--orphan", "unrelated"]);
        self.commit("unrelated root");
        self.git(&["tag", tag]);
        self.git(&["checkout", "--quiet", "main"]);
    }

    fn merge_pr_branch(&self, branch: &str, file: &str, content: &str, pr: u32, branch_label: &str) {
        self.git(&["checkout", "--quiet", "-b", branch]);
        fs::write(self.root.join(file), content).unwrap();
        self.git(&["add", file]);
        self.git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "-m",
            &format!("work for PR #{pr}"),
        ]);
        self.git(&["checkout", "--quiet", "main"]);
        self.git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "merge",
            "--quiet",
            "--no-ff",
            branch,
            "-m",
            &format!("Merge pull request #{pr} from {branch_label}"),
        ]);
    }

    fn run(&self, args: &[&str], use_real_path: bool) -> Output {
        let path_env = if use_real_path {
            let mut paths = vec![self.bin_dir.clone()];
            paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
            std::env::join_paths(paths).unwrap()
        } else {
            // Expose only the symlinked git binary so host gh cannot be found.
            std::env::join_paths([self.bin_dir.clone()]).unwrap()
        };
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .env("CARGO_MANIFEST_DIR", self.root.join("xtask"))
            .env("PATH", path_env)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(parent) = self.root.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}

#[test]
fn writes_release_notes_changelog_rows_and_known_issues() {
    let fx = Fixture::new(true);
    let out = fx.run(
        &[
            "release-notes",
            "--version",
            "0.30.0",
            "--date",
            "2026-12-04",
            "--cut-line",
            "2026-12-04T07:00Z",
            "--cut-list",
            "900",
        ],
        true,
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let changelog = fs::read_to_string(fx.root.join("CHANGELOG.md")).unwrap();
    assert!(
        changelog.contains("Guard coolant before spindle start. (#42, PR #101) | 0.30.0 |"),
        "{changelog}"
    );
    assert!(
        changelog.contains("Merge pull request #102 from mkinney/feat-102 (#43, PR #102) | 0.30.0 |"),
        "{changelog}"
    );
    assert!(changelog.contains("Initial shipped feature (#1, PR #10) | 0.29.0 |"));

    let notes = fs::read_to_string(fx.root.join("RELEASE_NOTES.md")).unwrap();
    assert!(notes.starts_with("# CamCraft 0.30.0 (clean-room implementation)"));
    assert!(notes.contains("Released 2026-12-04."), "{notes}");
    assert!(notes.contains("2 pull request(s) merged since v0.29.0."), "{notes}");
    assert!(notes.contains("- #902 (P1): Known P1 gouge"), "{notes}");
    assert!(notes.contains("- #903 (P2): Known P2 regression"), "{notes}");
    assert!(!notes.contains("#900"), "cut-list arg issue should be excluded: {notes}");
    assert!(!notes.contains("#901"), "cut-list label issue should be excluded: {notes}");
    assert!(notes.contains("`PROCESS_VERSION` went from 180 to 181"), "{notes}");
    assert!(notes.contains("\n---\n\n# CamCraft 0.29.0"), "{notes}");
}

#[test]
fn missing_gh_returns_a_clean_error() {
    let fx = Fixture::new(false);
    let out = fx.run(&["release-notes", "--version", "0.30.0"], false);
    assert!(!out.status.success(), "expected non-zero exit without gh");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("gh CLI is missing from PATH"),
        "unexpected stderr: {stderr}"
    );
}

/// Runs `release-notes` with `--dry-run` and returns (success, stdout, stderr).
fn dry_run(fx: &Fixture, args: &[&str]) -> (bool, String, String) {
    let mut all = vec!["release-notes"];
    all.extend_from_slice(args);
    all.push("--dry-run");
    let out = fx.run(&all, true);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn historical_release_starts_at_its_preceding_tag_with_a_newer_tag_present() {
    let fx = Fixture::new(true);
    fx.git(&["tag", "v0.30.0"]);
    fx.merge_pr_branch("pr-103", "file_c.txt", "c\n", 103, "mkinney/fix-103");
    fx.git(&["tag", "v0.31.0"]);

    let (ok, stdout, stderr) = dry_run(&fx, &["--version", "0.30.0", "--to", "v0.30.0"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("2 pull request(s) merged since v0.29.0."), "{stdout}");
    assert!(!stdout.contains("v0.31.0") && !stdout.contains("PR #103"), "{stdout}");
}

#[test]
fn unrelated_tag_is_skipped_and_bad_ranges_are_refused() {
    let fx = Fixture::new(true);
    // v0.30.0 is newer than v0.29.0 and older than the release, but not in the history of HEAD.
    fx.tag_unrelated_history("v0.30.0");

    let (ok, stdout, stderr) = dry_run(&fx, &["--version", "0.31.0"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("2 pull request(s) merged since v0.29.0."), "{stdout}");

    let (ok, _, stderr) = dry_run(&fx, &["--version", "0.31.0", "--from", "v0.30.0"]);
    assert!(!ok, "an unrelated range must be refused");
    assert!(stderr.contains("is unrelated") && !stderr.contains("panicked"), "{stderr}");

    let (ok, _, stderr) = dry_run(&fx, &["--version", "0.31.0", "--from", "HEAD", "--to", "v0.29.0"]);
    assert!(!ok, "a reversed range must be refused");
    assert!(stderr.contains("is reversed or diverged") && !stderr.contains("panicked"), "{stderr}");

    let (ok, _, stderr) = dry_run(&fx, &["--version", "0.31.0", "--from", "no-such-ref"]);
    assert!(!ok, "an unknown ref must be refused");
    assert!(stderr.contains("--from 'no-such-ref' is not a commit"), "{stderr}");

    // No tag older than 0.29.0 exists: the default start is refused, not guessed.
    let (ok, _, stderr) = dry_run(&fx, &["--version", "0.29.0"]);
    assert!(!ok, "no preceding tag must be refused");
    assert!(stderr.contains("no vX.Y.0 tag older than 0.29.0"), "{stderr}");
}
