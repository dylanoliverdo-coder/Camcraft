// Provenance: issues #1922 and #3184 and the repository's post-merge workflow
// contract; GitHub's public Actions documentation (concurrency groups).
use std::{fs, path::Path};

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/post-merge.yml");
    fs::read_to_string(path).expect("read the post-merge workflow")
}

/// The lines of one job: indented past the job key, up to the next job.
fn job(workflow: &str, name: &str) -> Vec<String> {
    let key = format!("\n  {name}:\n");
    let body = workflow.split_once(&key).unwrap_or_else(|| panic!("the workflow has a {name} job")).1;
    body.lines()
        .take_while(|line| line.is_empty() || line.starts_with("    "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn post_merge_runs_each_commit_on_its_own() {
    let workflow = workflow();
    let concurrency = workflow
        .split_once("\nconcurrency:\n")
        .expect("the workflow has top-level concurrency")
        .1
        .split("\njobs:\n")
        .next()
        .expect("read the concurrency block");
    // One group per commit (#3184): a second push never waits behind the
    // running gate, and a third push never cancels the waiting one. A red run
    // then names exactly its own commit.
    assert!(
        concurrency.lines().any(|line| line == "  group: post-merge-${{ inputs.ref || github.sha }}"),
        "each pushed commit gets its own concurrency group: {concurrency}"
    );
    assert!(
        concurrency.lines().any(|line| line == "  cancel-in-progress: false"),
        "a later merge must not cancel a running post-merge gate: {concurrency}"
    );
}

#[test]
fn post_merge_reports_one_at_a_time_with_full_history() {
    let report = job(&workflow(), "report");
    // Runs finish out of order now: the reports go one at a time, and the
    // report script needs the history to see if its commit is older (#3184).
    let at = report
        .iter()
        .position(|line| line == "    concurrency:")
        .expect("the report job has its own concurrency");
    assert_eq!(report.get(at + 1).map(String::as_str), Some("      group: post-merge-report"), "{report:#?}");
    assert_eq!(report.get(at + 2).map(String::as_str), Some("      cancel-in-progress: false"), "{report:#?}");
    assert!(
        report.iter().any(|line| line.trim() == "fetch-depth: 0"),
        "the report job checks out the full history: {report:#?}"
    );
    assert!(
        !report.iter().any(|line| line.trim() == "fetch-depth: 1"),
        "the report job does not check out one commit only: {report:#?}"
    );
}

#[test]
fn post_merge_builds_the_wasm_shell_on_the_self_hosted_runner() {
    // #5836: a wasm break must go red on main before a cut. The job runs on
    // the post-merge runner only (no hosted minutes, no PR trigger) and
    // reads no secrets.
    let wf = workflow();
    let wasm = job(&wf, "wasm").join("\n");
    assert!(wasm.contains("runs-on: [self-hosted, camcraft-post-merge]"), "wasm job is self-hosted only");
    assert!(wasm.contains("bash web/build-app-wasm.sh"), "wasm job runs the build script");
    assert!(!wasm.contains("secrets."), "wasm job reads no secrets");
    assert!(wasm.contains("needs: verdict"), "wasm runs after the lanes are joined, never next to a lane");
    assert!(
        wasm.contains("CARGO_BUILD_JOBS=\"$CAMCRAFT_GATE_JOBS\""),
        "wasm build forwards the gate job cap to cargo"
    );
    let report = job(&wf, "report").join("\n");
    assert!(report.contains("needs: [gate, verdict, wasm]"), "report waits for the wasm job");
    assert!(report.contains("needs.wasm.result"), "a red wasm job reaches the report status");
    assert!(
        wasm.contains("crates/|assets/"),
        "the wasm path filter covers every crate and assets/"
    );
    let on = wf.split_once("\non:\n").and_then(|(_, r)| r.split_once("\nenv:")).expect("on: before env:").0;
    assert!(!on.contains("pull_request") && !on.contains("schedule"), "no PR or schedule trigger");
}
