---
name: runners
description: The self-hosted GitHub Actions runners and workflows of NeoTech/Camcraft - the cut runner (`cut.yml`), the post-merge gate (`post-merge.yml`), the PR test runner (`pr-test.yml`), the billed-minutes budget of `release.yml`, machine requirements, runner labels, registration and the safety rules. Use when you install or change a runner, change a file in `.github/workflows/`, start or read a `pr-test.yml`, `post-merge.yml` or `cut.yml` run, or must decide if a trigger is permitted.
---

# runners - self-hosted runners and the workflows on them

Read first: `docs/process/testing.md` (AGENTS.md **Process layers**).

The rules are in AGENTS.md: "GitHub Actions minutes are budgeted", "The cut
runner", "The post-merge gate", "The PR test runner". This skill has the
details. If the two disagree, AGENTS.md is correct.

## Triggers and budget

- The budget is 3000 billed minutes each month. Windows counts 2x and macOS
  10x.
- Nothing runs on a PR trigger. The quick and batch tiers run locally
  (`gate` skill) or on a self-hosted runner.
- The permitted triggers are `workflow_dispatch`, `workflow_call` (for
  reusable sub-workflows), the tag push of `release.yml`, and the push to
  `main` of `post-merge.yml` (self-hosted jobs only).
- Never add a `push`, `pull_request` or `schedule` trigger without the
  maintainer's approval.
- Never add a trigger that a fork PR can start to a workflow with
  self-hosted jobs. A fork PR must not run code on the maintainer's machine.
- `release.yml` runs on a cut tag (or `workflow_dispatch`), calls one
  reusable workflow for each artifact (`build-linux.yml`, `build-macos.yml`,
  `build-windows.yml`, `build-aur.yml`, `build-snap.yml`, `build-flatpak.yml`,
  `build-wasm.yml`, `build-site.yml`), and holds only orchestration, `publish`
  (`contents: write`) and `pages` (`pages: write`, `id-token: write`). Order:
  platform builds -> `publish` -> `wasm` -> `site` -> `pages`. Each
  `build-*.yml` also supports standalone `workflow_dispatch` with `ref` and
  JSON `runner` inputs (default: its GitHub-hosted label; no new self-hosted
  label without the maintainer). `ci.yml`, `nightly.yml` and `aur-package.yml`
  are removed.
- `cut.yml` (#1413) runs the release tier of a cut in lanes on the
  self-hosted runners of the `CUT_GATE_RUNNERS` variable, and tags the gated
  tip of the release branch. It starts `release.yml`; it does not replace
  it. Its tag `split/vX.Y.0` does not match the tag filter of `release.yml`.
  `.github/scripts/test-cut-branch-check.sh` tests its branch rule.
- Billed minutes of one cut: `cut.yml` 0 (self-hosted). `release.yml` and
  its `build-*.yml` sub-workflows about 230 by the job times of v0.18.0 (Linux jobs about 50, Windows 10 x2, macOS
  16 x10). The measured value is still to be recorded from the release run
  of the first `cut.yml` cut (Actions -> the run -> Usage).

## The cut runner (#1413)

The verdict job and the tag stage of `cut.yml` run on
`runs-on: [self-hosted, camcraft-cut]`, never on a GitHub-hosted runner
(#3253: `[self-hosted, linux]` matched every post-merge runner). The gate
stage is sharded (#5153, "The gate lanes" below).

**One cuts, the others serve main (#5684).** More than one runner can have
the label `camcraft-cut`, and such a runner can also have
`camcraft-post-merge` and `camcraft-pr-test`. On 2026-12-05 `neo` and `wopr`
had `camcraft-cut`; `neo-2` had the post-merge and PR-test labels only. Read
the labels at GitHub before you rely on this.

- `cut.yml` has one concurrency group, thus one cut job runs at a time. It
  takes one of the `camcraft-cut` runners. A runner runs one job at a time.
- The post-merge gate and the PR tests continue on the other runners. No
  workflow skips and no merge waits because a cut runs.
- A runner that runs a cut job is not a free runner (AGENTS.md
  **Post-merge hold**).
- A release gate run took about 2 hours for v0.28.0 and v0.29.0.
- The job budget below applies to a host that runs the cut and an other
  runner at the same time.

The machine needs:

- Linux x86-64, registered to NeoTech/Camcraft at repository level, with
  the labels `self-hosted`, `Linux`, `X64` and **`camcraft-cut`** (added in
  Settings -> Actions -> Runners -> the runner -> labels; no re-registration).
  Only a runner that meets this list gets `camcraft-cut`. An added name label
  is permitted. Size: 16 cores and about 64 GB RAM. Fewer cores work, but
  slower.
- Job budget (#2057): the sum of `-j` of all builds on one machine stays
  at or below its core count. The gate uses `CAMCRAFT_GATE_JOBS` (default
  6) for all its lanes together. A runner that is the only build on its
  machine can set `CAMCRAFT_GATE_JOBS` to its core count in its `.env`. A
  runner that shares the machine with other builds keeps the sum of their
  budgets at or below the core count.
- Disk: 100 GB free or more for the work directory (a clean `target/` with
  the release heavy lanes is 20-30 GB), plus the sccache cache.
- On the PATH of the runner service: the Rust toolchain (`~/.cargo/bin`, a
  stable rustc that builds the workspace), `git`, `gh`.
- The Linux build packages that `build-linux.yml` installs:
  `pkg-config`, `libwayland-dev`, `libxkbcommon-dev`, `libx11-dev`.
- For the UI suites, which open windows: `xvfb` (the workflow puts the gate
  in `xvfb-run -a` when no display is set) and the Mesa software drivers
  (`mesa-vulkan-drivers`, `libgl1-mesa-dri`).
- sccache: in the `.env` of the runner, set `RUSTC_WRAPPER` to the sccache
  binary and `SCCACHE_CACHE_SIZE` (for example 40G). Never set
  `CARGO_TARGET_DIR`. Each run builds in the `target/` of the workspace,
  which `actions/checkout` cleans; the compile cache keeps that cheap.

Registration:

1. The maintainer makes a token: Settings -> Actions -> Runners -> New
   self-hosted runner, Linux x64.
2. In the runner directory: `./config.sh --unattended --url
   https://github.com/NeoTech/Camcraft --token <token> --name <name>
   --labels <extra labels> --work <work dir>`.
3. Run it as a service: `./svc.sh install`, or a user systemd unit with
   linger enabled, so that it continues after logout.

Safety:

- Run the runner as an account without privileges. No sudo without a
  password. The `docker` group is equal to root.
- Keep "Require approval for all outside collaborators" on for fork PR
  workflows (Settings -> Actions -> General).
- Never approve the workflow run of a fork PR that adds or changes a file
  in `.github/workflows/`. Such a file can name `self-hosted`.

## The gate lanes (#5153)

The gate stage of `cut.yml` runs one job for each entry of the repository
variable `CUT_GATE_RUNNERS`, a JSON list of runner label lists. When the
variable is unset, the list is the cut runner alone: one job, as before.

- Setting it: Settings -> Secrets and variables -> Actions -> Variables ->
  New repository variable. Name: `CUT_GATE_RUNNERS`. Value, for example:
  `[["self-hosted","camcraft-cut"],["self-hosted","camcraft-post-merge"]]`.
  The order fixes the lane number: lane 1 is the first entry.
- The allowed runner classes, the maintainer-only variable and the `guard`
  job are in AGENTS.md "The cut runner". The guard refuses any other entry
  before a lane starts.
- Each lane runs `cargo xtask gate release --no-snapshots --lane k/n`. The
  release plan is the same, and every step is in exactly one lane.
- A lane is one job on one machine. Each machine builds its own `target/`,
  so the two builds of the plan (about 10 and 9 min on the v0.29.0 gate) are
  made in each lane. The steps after them are divided.
- The `verdict` job runs on `camcraft-cut`. It needs one green lane record
  from each lane (`cargo xtask gate-verdict`), and it records the tested tip
  only when every lane tested the same commit. The tag stage also stays on
  `camcraft-cut`, so a cut needs a cut runner even when every lane names a
  post-merge runner.
- Fewer machines than lanes: the extra lanes wait. A lane with no step is an
  error, and the verdict is red.

## The post-merge gate (#1451)

- `post-merge.yml` runs `cargo xtask gate batch` on each push to `main`,
  and on `workflow_dispatch` (input `ref`). It never runs on a PR trigger.
- The batch tier runs as lanes (#6065): the `gate` job is a matrix (the
  `lane:` list, N = its size). Each lane runs `--lane k/N` on its own runner
  and uploads `gate-logs-post-merge-<run id>-lane-<k>`. The `verdict` job
  joins them (`cargo xtask gate-verdict`, `post-merge-lanes.sh`): green only
  when each lane is green, complete and on the same head. A run takes N + 2
  runners (lanes, verdict, report). A re-run of the failed jobs re-runs only
  the red lanes and the verdict.
- Its jobs use the runner label `camcraft-post-merge` (the Linux runner
  `uma`). That runner does not have `camcraft-pr-test`, thus a PR test never
  waits for a gate.
- Each push to `main` has a separate run, and runs do not cancel one another.
  No agent cancels one on its own decision (AGENTS.md **Post-merge cancel**).
  With the maintainer's line for the runs: `gh run cancel <run id>`, then the
  log line on #3303.
- Changes under `site/` keep the post-merge gate because the site test step
  reads those paths (`site_step::INPUTS`).
- A cut does not stop it (#5684). Its one skip is a push that changes only
  docs or process paths (`.github/scripts/post-merge-skip.sh`, #4054).
- It reports through `.github/scripts/post-merge-report.sh`. Only its
  report job has `issues: write`.
- A red run opens or comments on the one issue `main is red (post-merge
  gate)`. The issue is `P2`. It is `P1` only when a failed suite is a
  wrong-output suite: a golden CL/NC suite or a recorded-post-stream suite,
  named in the anchored `OUTPUT_SUITES` list of the script.
- The next green run closes the issue. The workflow closes only an issue
  with `source:agent`. The report skips a commit older than the last
  reported one. A green run of a later commit ends the hold of an older
  run in any case (AGENTS.md **Post-merge hold**, "Which runs hold"). The
  merger reads the runs, not only the issue.
- If the runner is down, use the local batch gate (`gate` skill).
- Stalls (#3303). The step "Batch gate tier" has `timeout-minutes: 75`; the
  job cap of 90 stays. The xtask watchdog (`gate` skill, "Stall watchdog")
  kills a step that is silent for 15 minutes (`CAMCRAFT_GATE_STALL_MIN`).
- A red run with no `FAIL` row, but with a `STALL` row or the line `gate
  step TIMEOUT`, is a runner stall. The report opens and comments on no
  issue. It writes one warning: `runner stall: <step> on <runner>`.
- A red run with a `FAIL` row, or with a `FAIL in` line of a step that
  ended before the gate stopped, is a red main. This is true also when it
  has a `STALL` row or the timeout line. A red run with no summary and no timeout line (xtask did not build)
  is a red main too.
- AGENTS.md **Runner stops** says what the coordinator does with a stall.

### Runner check before the label `camcraft-post-merge` (#5369)

Run these on the runner host, as the runner's user, in the runner's
environment, before the runner gets the label `camcraft-post-merge`. Each
must pass. The rule is AGENTS.md **Runner fault re-run**.

```bash
case "$CARGO_HOME" in /*) echo "CARGO_HOME ok: $CARGO_HOME";; *) echo "FAIL: CARGO_HOME is not absolute: '$CARGO_HOME'"; exit 1;; esac
cargo clippy --version && rustfmt --version          # both present
git clone --depth 1 https://github.com/NeoTech/Camcraft /tmp/runner-check && \
  (cd /tmp/runner-check && cargo fetch --locked)      # git dependencies resolve
rm -rf /tmp/runner-check
```

Re-run on a different runner after a proven runner fault:

1. Remove the label `camcraft-post-merge` from the faulty runner
   (repository Settings, Actions, Runners), so that it takes no job.
2. Confirm that a different runner with the label is online and passed
   the check above.
3. `gh run rerun <run id>`. A re-run keeps the push event, so its report
   updates the `main is red` issue. A `workflow_dispatch` with `ref`
   reports nothing to that issue.
4. Log the fault and the re-run on #3303. The `main is red` issue stays
   open until a run is green.
5. Give the label back to the faulty runner only after it passes the check.

## The PR test runner (#1420)

`pr-test.yml` runs the build and tests of a PR review on the maintainer's
self-hosted runners. It bills no minutes and needs no 10-20 GB worktree on
the reviewer's machine.

- Trigger: `workflow_dispatch` only. Inputs: the PR number and the head SHA
  that the reviewer read. The token is read-only. There are no secrets.
- It checks out `refs/pull/<N>/head` and refuses a different head.
- It refuses a diff (listed with `--no-renames`) that touches: `build.rs`,
  `.github/`, `scripts/`, a `.cargo/` directory at any depth, a
  `Cargo.toml` or `Cargo.lock`, a toolchain file, `xtask/`.
- It trial-merges with main, then runs `cargo xtask gate quick --base
  origin/main` and clippy on the touched crates. The ui suites run in
  `xvfb-run` with the Mesa software drivers.
- Only the PR-reviewer agent starts it, after it read the diff.
- It runs only for a collaborator's PR. The workflow checks the author's
  push access and refuses other authors. Other PRs build locally. The
  refusal list does not stop hostile test code: that is the reason for this
  rule.
- Start it only when a runner with the label is online and does not run a cut
  job. Never send a "read, not built" PR.
- If there is no runner, or the run is cancelled, times out or does not
  start, the review builds locally or says "not built". It never says
  "pass".
- The job uses the runner label `camcraft-pr-test`. Each self-hosted runner
  with the label can take it: Linux (`len`) or macOS (`m3`).
- On macOS the UI suites open real windows, thus that runner needs a
  logged-in session. The per-OS pinned readings run the arm of that OS.
- Each PR test runner has its own OS user, HOME, cargo home and sccache
  directory. It shares none of them with the cut runner.
- Windows-only readings (`cfg(windows)`, per-OS pinned values) run locally
  for the touched suites.
