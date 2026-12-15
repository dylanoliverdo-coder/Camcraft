// Provenance: issue #6065 - the post-merge batch gate runs as a matrix of lanes
// (`cargo xtask gate batch --lane k/N`, #2908), one verdict joins them, and the
// red-main issue names the lane and the step. GitHub's public Actions documentation
// (matrix strategy, job outputs, artifacts); our own AGENTS.md "Post-merge hold".
use std::{fs, path::Path};

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/post-merge.yml");
    fs::read_to_string(path).expect("read the post-merge workflow")
}

/// The text of one job: from its key up to the next job key.
fn job(wf: &str, name: &str) -> String {
    let body = wf.split_once(&format!("\n  {name}:\n")).unwrap_or_else(|| panic!("the workflow has a {name} job")).1;
    body.lines().take_while(|l| l.is_empty() || l.starts_with("    ")).collect::<Vec<_>>().join("\n")
}

#[test]
fn each_lane_runs_its_share_of_the_batch_tier_on_the_same_commit() {
    let gate = job(&workflow(), "gate");
    assert!(gate.contains("      fail-fast: false"), "a red lane does not cancel the others:\n{gate}");
    assert!(gate.contains("        lane: ["), "the gate job is a lane matrix:\n{gate}");
    assert!(gate.contains("lane=\"${{ matrix.lane }}/${{ strategy.job-total }}\""), "the lane count is the matrix size:\n{gate}");
    assert!(gate.contains("cargo xtask gate batch --lane \"$lane\""), "each lane runs the batch tier with --lane:\n{gate}");
    assert!(gate.contains("ref: ${{ inputs.ref || github.sha }}"), "each lane checks out the commit of the run:\n{gate}");
    assert!(gate.contains("git rev-parse HEAD > lane-head.txt"), "each lane records its head:\n{gate}");
    assert!(gate.contains("lanes: ${{ strategy.job-total }}"), "the verdict learns the lane count:\n{gate}");
    assert!(gate.contains("name: gate-logs-post-merge-${{ github.run_id }}-lane-${{ matrix.lane }}"), "one artifact per lane:\n{gate}");
}

#[test]
fn the_run_is_green_only_when_the_verdict_of_all_lanes_is_green() {
    let wf = workflow();
    let verdict = job(&wf, "verdict");
    assert!(verdict.contains("    needs: gate"), "{verdict}");
    assert!(verdict.contains("pattern: gate-logs-post-merge-${{ github.run_id }}-lane-*"), "{verdict}");
    assert!(verdict.contains("cargo xtask gate-verdict lanes"), "{verdict}");
    assert!(verdict.contains("bash .github/scripts/post-merge-lanes.sh"), "{verdict}");
    assert!(verdict.contains("[ \"$v\" -eq 0 ] && [ \"$j\" -eq 0 ]"), "a red verdict or a join fault fails the job:\n{verdict}");
    // The report reads the joined output under the name the one-job gate used.
    assert!(verdict.contains("name: gate-logs-post-merge-${{ github.run_id }}-${{ github.run_attempt }}"), "{verdict}");
    let report = job(&wf, "report");
    assert!(report.contains("    needs: [gate, verdict, wasm]"), "{report}");
    assert!(
        report.contains("STATUS: ${{ needs.gate.result == 'success' && needs.verdict.result == 'success' && needs.wasm.result == 'success' && 'success' || 'failure' }}"),
        "green only when each lane, the verdict and the wasm job succeed; a skipped wasm job is not green:\n{report}"
    );
    assert!(
        report.contains("WASM_RESULT: ${{ needs.wasm.result }}"),
        "the wasm result reaches the report script, which names a red wasm job:\n{report}"
    );
}

// The scripts run on Linux only, so these runs are unix only.
#[cfg(unix)]
mod script {
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

    const FAKE_GH: &str = "#!/usr/bin/env bash\nprintf '%s\\n' \"$*\" >> \"$FAKE_DIR/log\"\nexit 0\n";
    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    fn scripts() -> PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/scripts")
    }

    /// A lane artifact directory `<dir>/lanes/gate-logs-post-merge-1-lane-<k>`.
    fn lane(dir: &std::path::Path, k: usize, runner: &str, head: &str, output: &str) {
        let d = dir.join("lanes").join(format!("gate-logs-post-merge-1-lane-{k}"));
        fs::create_dir_all(&d).expect("lane dir");
        fs::write(d.join("gate-output.txt"), output).expect("output");
        fs::write(d.join("lane-runner.txt"), format!("{runner}\n")).expect("runner");
        fs::write(d.join("lane-head.txt"), format!("{head}\n")).expect("head");
    }

    /// Joins the lanes of `dir` (3 lanes), then runs the report (STATUS=failure) on the joined output.
    /// Returns (join exit code, joined output, report stdout, gh calls).
    fn join_and_report(dir: &std::path::Path) -> (i32, String, String, String) {
        let joined = dir.join("gate-output.txt");
        let join = Command::new("bash")
            .arg(scripts().join("post-merge-lanes.sh"))
            .env("LANE_DIR", dir.join("lanes"))
            .env("LANES", "3")
            .env("OUT", &joined)
            .env_remove("GITHUB_OUTPUT")
            .output()
            .expect("run the join");
        let gh = dir.join("gh");
        fs::write(&gh, FAKE_GH).expect("fake gh");
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("chmod");
        fs::write(dir.join("log"), "").expect("log");
        let out = Command::new("bash")
            .arg(scripts().join("post-merge-report.sh"))
            .current_dir(dir)
            .env("GH", &gh)
            .env("FAKE_DIR", dir)
            .env("REPO", "o/r")
            .env("SHA", SHA)
            .env("STATUS", "failure")
            .env("RUN_URL", "https://run")
            .env("RUNNER", "lane 1/3=r1, lane 2/3=r2, lane 3/3=r3")
            .env("OUTPUT", &joined)
            .output()
            .expect("run the report");
        assert!(out.status.success(), "report exit 0: {}", String::from_utf8_lossy(&out.stderr));
        (
            join.status.code().unwrap_or(-1),
            fs::read_to_string(&joined).unwrap_or_default(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            fs::read_to_string(dir.join("log")).expect("gh log"),
        )
    }

    fn fresh(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("camcraft-post-merge-lanes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        dir
    }

    const GREEN: &str = "[01] debug build: post\n== gate summary (batch) - logs in gate-logs/x\n  ok      40s  debug build: post\n  ok       2s  post suites: lib\n";

    #[test]
    fn a_red_lane_names_its_lane_runner_and_step_in_the_issue() {
        let dir = fresh("red");
        lane(&dir, 1, "r1", SHA, GREEN);
        lane(&dir, 2, "r2", SHA, "[05] app suites: red\n     FAIL in 3s failed: tests/red.rs\n== gate summary (batch) - logs in gate-logs/y\n  FAIL     3s  app suites: red  failed: tests/red.rs\n");
        lane(&dir, 3, "r3", SHA, GREEN);
        let (code, joined, out, log) = join_and_report(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(code, 0, "same head: the join is clean:\n{joined}");
        // One summary header: the progress lines of later lanes are not summary rows.
        assert_eq!(joined.matches("== gate summary").count(), 1, "{joined}");
        assert!(joined.contains("  FAIL     3s  lane 2/3 (r2): app suites: red  failed: tests/red.rs"), "{joined}");
        assert!(!out.contains("runner stall"), "{out}");
        assert!(log.contains("issue create") && log.contains("lane 2/3 (r2): app suites: red"), "the issue names the lane: {log}");
    }

    #[test]
    fn a_stall_in_one_lane_is_a_runner_stall_that_names_the_lane() {
        let dir = fresh("stall");
        lane(&dir, 1, "r1", SHA, GREEN);
        lane(&dir, 2, "r2", SHA, GREEN);
        lane(&dir, 3, "r3", SHA, "== gate summary (batch) - logs in gate-logs/z\n  STALL   901s  ui suites: lib  stall: no output for 15min\n");
        let (_, _, out, log) = join_and_report(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert!(out.contains("runner stall: lane 3/3 (r3): ui suites: lib"), "{out}");
        assert!(!log.contains("issue create") && !log.contains("issue comment"), "no issue write: {log}");
    }

    #[test]
    fn a_missing_lane_is_named_in_the_red_issue() {
        let dir = fresh("missing");
        lane(&dir, 1, "r1", SHA, GREEN);
        lane(&dir, 3, "r3", SHA, GREEN);
        let (_, joined, _, log) = join_and_report(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert!(joined.contains("lane 2/3: no gate output"), "{joined}");
        assert!(log.contains("issue create") && log.contains("lane 2/3: no gate output"), "{log}");
    }

    #[test]
    fn lanes_on_different_heads_fail_the_join() {
        let dir = fresh("heads");
        lane(&dir, 1, "r1", SHA, GREEN);
        lane(&dir, 2, "r2", "fedcba9876543210fedcba9876543210fedcba98", GREEN);
        lane(&dir, 3, "r3", SHA, GREEN);
        let (code, joined, _, log) = join_and_report(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(code, 1, "two heads are no gate of one commit:\n{joined}");
        assert!(joined.contains("lane 2/3 ran fedcba"), "{joined}");
        assert!(log.contains("lane 2/3 ran fedcba"), "the issue names the lane: {log}");
    }
}
