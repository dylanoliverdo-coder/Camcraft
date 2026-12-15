// Provenance: issue #6117 and docs/process/merge.md ("Which runs hold");
// GitHub's public gh CLI documentation (run list, run view).
use std::{fs, path::Path};

#[test]
fn the_walk_reads_the_job_that_a_skipped_run_does_not_run() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let wf = fs::read_to_string(root.join(".github/workflows/post-merge.yml")).expect("read post-merge.yml");
    let verdict = wf.split_once("\n  verdict:\n").expect("the workflow has a verdict job").1;
    let job: Vec<&str> = verdict.lines().take_while(|l| l.is_empty() || l.starts_with("    ")).collect();
    // The walk finds the job by this name: a `name:` line would rename it.
    assert!(!job.iter().any(|l| l.starts_with("    name:")), "the verdict job keeps its key as its name: {job:#?}");
    assert!(
        job.iter().any(|l| l.starts_with("    if: ") && l.contains("needs.gate.outputs.skipped != 'true'")),
        "a skipped gate skips the verdict job: {job:#?}"
    );
}

// The workflow and the merger run the script on Linux; the test is unix only.
#[cfg(unix)]
mod walk {
    use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

    // `run list` prints the runs file; `run view <id>` prints the verdict
    // conclusion of that run, and fails when there is no file for it.
    const FAKE_GH: &str = r#"#!/usr/bin/env bash
case "$1 $2" in
  "run list") cat "$FAKE_DIR/runs" ;;
  "run view") cat "$FAKE_DIR/verdict-$3" ;;
  *) exit 1 ;;
esac
"#;

    /// Runs the walk over `runs` (newest first: id, status, conclusion,
    /// verdict-job conclusion or None for a failed job read).
    fn walk(name: &str, runs: &[(u32, &str, &str, Option<&str>)]) -> (Option<i32>, String) {
        let dir = std::env::temp_dir().join(format!("camcraft-post-merge-hold-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("make the temp dir");
        let gh = dir.join("gh");
        fs::write(&gh, FAKE_GH).expect("write the fake gh");
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("make the fake gh executable");
        let mut list = String::new();
        for (id, status, conclusion, verdict) in runs {
            list.push_str(&format!("{id}|0123456789abcdef|{status}|{conclusion}\n"));
            if let Some(v) = verdict {
                fs::write(dir.join(format!("verdict-{id}")), format!("{v}\n")).expect("write a verdict");
            }
        }
        fs::write(dir.join("runs"), list).expect("write the runs");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/scripts/post-merge-hold.sh");
        let out = Command::new("bash")
            .arg(script)
            .env("GH", &gh)
            .env("FAKE_DIR", &dir)
            .output()
            .expect("run the walk");
        let _ = fs::remove_dir_all(&dir);
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
    }

    const DONE: &str = "completed";

    #[test]
    fn a_failed_code_run_below_a_skipped_run_still_holds() {
        let (code, out) = walk(
            "below",
            &[
                (3, DONE, "success", Some("skipped")),
                (2, DONE, "failure", None),
                (1, DONE, "success", Some("success")),
            ],
        );
        assert_eq!(code, Some(1), "{out}");
        assert!(out.contains("holds: run 2"), "{out}");
        assert!(out.contains("passed over: run 3"), "{out}");
    }

    #[test]
    fn running_code_runs_and_skipped_runs_above_a_green_run_do_not_hold() {
        let (code, out) = walk(
            "clear",
            &[
                (3, DONE, "success", Some("skipped")),
                (2, "in_progress", "", None),
                (1, DONE, "success", Some("success")),
            ],
        );
        assert_eq!(code, Some(0), "{out}");
        assert!(out.contains("green: run 1"), "{out}");
    }

    #[test]
    fn a_later_green_run_ends_the_hold_of_an_older_run() {
        let (code, out) = walk("ended", &[(2, DONE, "success", Some("success")), (1, DONE, "cancelled", None)]);
        assert_eq!(code, Some(0), "{out}");
    }

    #[test]
    fn a_failed_job_read_permits_no_merge() {
        let (code, out) = walk("unread", &[(1, DONE, "success", None)]);
        assert_eq!(code, Some(2), "{out}");
    }

    #[test]
    fn a_list_with_no_green_run_permits_no_merge() {
        let (code, out) = walk("none", &[(2, DONE, "success", Some("skipped")), (1, DONE, "success", Some(""))]);
        assert_eq!(code, Some(2), "{out}");
    }
}
