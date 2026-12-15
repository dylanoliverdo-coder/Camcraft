## #5153 - Shard the release tier of the cut gate over a runner matrix

**What was decided**

The gate stage of `cut.yml` runs one job for each entry of the
repository variable `CUT_GATE_RUNNERS`, a JSON list of runner label lists.
Each job runs `cargo xtask gate release --no-snapshots --lane k/n`, so
every step of the release plan is in exactly one lane. One `verdict` job
reads the lane records with `cargo xtask gate-verdict`, is green only when
every lane is green, and records the tested tip in `cut-tip-vX.Y.Z` only
then. The tag stage stays on `[self-hosted, camcraft-cut]`.

A `guard` job refuses a list with a runner class other than
`["self-hosted","camcraft-cut"]` or `["self-hosted","camcraft-post-merge"]`,
or more than 16 lanes (`cargo xtask cut-runners`).

**Why**

Part 1 of #5153: the release tier of a cut took about 2 h on one runner.
The steps after the two whole-workspace builds divide over M machines, so
the cut gate falls towards 30-40 min. The verdict refuses each missing,
red, void, empty or mismatched lane, so the speed gain does not weaken
"the tagged tree is exactly the gated tree".

**Considered and dropped**

- A scheduled heavy run before the cut (part 2). It needs a new workflow
  trigger, which only the maintainer may approve. Not in this PR.
- Sharding the two whole-workspace builds. Each lane needs its own
  `target/`, so each lane builds; the builds do not divide.
- Checking `CUT_GATE_RUNNERS` inside the matrix expression. A matrix value
  cannot refuse a run, so a separate `guard` job does the check.
- Including `github.run_attempt` in the lane artifact names. A second
  attempt would then leave two records for each lane in the same run, and
  the verdict would be red for an unclear cause. The `release-cut` skill
  instead says that a red gate starts again as a new run.

**Cost to change**

The lane split is `xtask/src/lane_split.rs` plus the matrix in `cut.yml`.
A different runner class is one row in `cut_runners::ALLOWED`. A cut on
one runner stays the default when the variable is unset, so dropping the
shard is deleting the `guard` job and the matrix.
