// Provenance: issue #5153 - the gate stage of a cut runs one job for each entry of the
// CUT_GATE_RUNNERS repository variable, each job runs `cargo xtask gate release --lane k/n`,
// and one verdict job needs a green lane record from every lane. These pin the workflow text
// that the shard depends on: GitHub's public Actions documentation (`strategy.matrix`,
// `strategy.job-index`, `strategy.job-total`, `needs`, `if: always()`).
use std::path::Path;

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/cut.yml");
    std::fs::read_to_string(path).expect("read the cut workflow")
}

/// The block of a top-level key (`on:`, `env:`, `jobs:`): its line to the next line that starts in
/// column 0 and is not a comment.
fn top_block<'a>(wf: &'a str, key: &str) -> &'a str {
    let marker = format!("\n{key}:\n");
    let start = wf.find(&marker).unwrap_or_else(|| panic!("a {key}: block")) + marker.len();
    let rest = &wf[start..];
    let end = rest
        .match_indices('\n')
        .map(|(i, _)| i + 1)
        .find(|&i| rest[i..].starts_with(|c: char| c != ' ' && c != '\n' && c != '#'))
        .unwrap_or(rest.len());
    &rest[..end]
}

/// The block of a job: its `  name:` line to the next line that starts with exactly two spaces.
fn job_block<'a>(wf: &'a str, name: &str) -> &'a str {
    let marker = format!("\n  {name}:\n");
    let start = wf.find(&marker).unwrap_or_else(|| panic!("the {name} job")) + marker.len();
    let rest = &wf[start..];
    let end = rest
        .match_indices('\n')
        .map(|(i, _)| i + 1)
        .find(|&i| rest[i..].starts_with("  ") && !rest[i..].starts_with("   "))
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn the_gate_stage_is_one_job_for_each_lane_of_the_variable() {
    let wf = workflow();
    let gate = job_block(&wf, "gate");
    assert!(gate.contains("fail-fast: false"), "a red lane does not cancel the other lanes:\n{gate}");
    let guard = job_block(&wf, "guard");
    assert!(
        gate.contains("runner: ${{ fromJSON(needs.guard.outputs.lanes) }}"),
        "the matrix reads the validated lanes from guard"
    );
    assert!(
        guard.contains("[\"self-hosted\",\"camcraft-cut\"]"),
        "the default is the cut runner alone: one lane, as before"
    );
    assert!(gate.contains("runs-on: ${{ matrix.runner }}"), "each lane runs on its own runner:\n{gate}");
    assert!(gate.contains("--no-snapshots --lane"), "the gate job passes --lane to xtask");
    assert!(gate.contains("name: cut-lane-"), "a lane artifact per lane");
    assert!(gate.contains("lane-tip.txt"), "the lane uploads the commit that it tested");
}

#[test]
fn one_verdict_job_needs_a_record_from_every_lane() {
    let wf = workflow();
    let verdict = job_block(&wf, "verdict");
    assert!(
        verdict.contains("if: ${{ always() && inputs.stage == 'gate' }}"),
        "it runs after a red lane too:\n{verdict}"
    );
    assert!(verdict.contains("needs: gate"), "it waits for every lane");
    assert!(verdict.contains("actions: read"), "it reads the lane artifacts");
    assert!(verdict.contains("cargo xtask gate-verdict lanes"), "the records make one verdict");
    assert!(
        verdict.contains("find lanes -mindepth 2 -name lane-result.tsv"),
        "the verdict finds each lane record at the depth the artifact has:\n{verdict}"
    );
    assert!(
        !verdict.contains("lanes/cut-lane-*/lane-result.tsv"),
        "a one-directory glob misses the lane record (the BLOCKER of e8632e3d2):\n{verdict}"
    );
    assert!(verdict.contains("name: cut-tip-v${{ inputs.version }}"), "the tag stage's artifact");
    assert!(verdict.contains("gate-logs-v${{ inputs.version }}"), "the lane logs, as one set");
    assert!(
        verdict.contains("runs-on: [self-hosted, camcraft-cut]"),
        "the verdict itself stays on a cut runner:\n{verdict}"
    );
    assert!(
        verdict.contains("if: ${{ success() && needs.gate.result == 'success' && !inputs.dry_run }}"),
        "only a green non-dry-run gate records cut-tip:\n{verdict}"
    );
    assert!(
        verdict.contains("if: ${{ always() && needs.gate.result != 'success' }}"),
        "a failed lane job fails the verdict:\n{verdict}"
    );
}

#[test]
fn the_tag_stage_stays_on_the_cut_runner() {
    let wf = workflow();
    let tag = job_block(&wf, "tag");
    assert!(tag.contains("runs-on: [self-hosted, camcraft-cut]"), "the tag needs a cut runner:\n{tag}");
    assert!(tag.contains("if: ${{ inputs.stage == 'tag' }}"), "a gate run never tags");
}

#[test]
fn the_runner_guard_refuses_a_foreign_runner_before_a_lane_starts() {
    let wf = workflow();
    let guard = job_block(&wf, "guard");
    assert!(
        guard.contains("runs-on: [self-hosted, camcraft-cut]"),
        "the guard itself runs on a cut runner:\n{guard}"
    );
    assert!(guard.contains("LANES: ${{ vars.CUT_GATE_RUNNERS }}"), "it reads the variable");
    assert!(guard.contains("cargo xtask cut-runners --max 16"), "it refuses another class and too many lanes");
    assert!(guard.contains("if: ${{ inputs.stage == 'gate' }}"), "it checks a gate run only");
    let gate = job_block(&wf, "gate");
    assert!(gate.contains("needs: guard"), "no lane starts before the guard:\n{gate}");
}

#[test]
fn nothing_runs_on_a_trigger_that_a_fork_can_start() {
    let wf = workflow();
    let on = top_block(&wf, "on");
    let keys: Vec<&str> = on
        .lines()
        .filter(|l| l.starts_with("  ") && !l.starts_with("    "))
        .filter_map(|l| l.trim().split(':').next())
        .collect();
    assert_eq!(
        keys,
        vec!["workflow_dispatch"],
        "only workflow_dispatch is allowed under on:\n{on}"
    );
}

#[test]
fn the_workflow_has_a_dry_run_input() {
    let wf = workflow();
    assert!(wf.contains("dry_run:") || wf.contains("dry-run: "), "the workflow has a dry_run input");
}
