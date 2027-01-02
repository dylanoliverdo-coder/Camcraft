# Testing - a layer of AGENTS.md

This file is a layer of `AGENTS.md` (**Process layers**). Its rules moved
here from `AGENTS.md` without a change of words. Where the text says "this
file", it means `AGENTS.md` and all its layers in `docs/process/`. If a
skill and this layer disagree, this layer is correct.

## Testing

Tests of what `crates/app/src` defines (commands, the project file, the
schema, operations, MCP, the CLI) are in `crates/app/tests/`. UI and event
tests are in `crates/ui/tests/`; they start the real app through
`test_harness.rs` (helpers in `ui::test_harness`, app fixtures in
`crates/app/tests/common/mod.rs`). Each other crate has its own tests.

- **A test lives with the code it tests.** A new test file goes in the
  lowest crate that provides all that it imports. Its Gate map names that
  crate (`camcraft_post::post::engine`, not `app::post`). A file in
  `crates/app/tests/` must import something that `crates/app/src` defines. A
  test that needs the output of a different crate reads a recorded file
  (`.cl`, `.cnc`); it does not import that crate's generator.
- **New tests join a directory suite.** Add a new integration test to an
  existing domain directory suite (`tests/<suite>/<submod>.rs`) before you
  make a new top-level test binary (#3187).
  - The suites in `ISOLATED` (`xtask/src/lanes.rs`) and `SLOW_BINARIES`
    (`xtask/src/plan.rs`) are exempt. They must stay separate binaries.
  - A new top-level file in `crates/*/tests/` needs a one-line reason in the
    PR body.
  - Why: each test binary of `camcraft-app` is about 100 MB. The count of
    test binaries went from 412 to 1,020 in ten days.
- **Three gate tiers - never hours per change.** One command on all
  systems: `cargo xtask gate <tier>`. `scripts/gate.ps1` and
  `scripts/gate.sh` are wrappers for it. The `gate` skill has the flags, the
  test selection, the compile cache and the heavy lanes.

  | Tier | When | Target | Runs |
  |---|---|---|---|
  | quick | each patch, by the agent or gate-runner | ≤ 5 min | only the test binaries that the diff touches, one step for each binary; the whole-file steps of one test root run in one process; clippy -D warnings for the crates the diff touches; debug; no heavy lanes. A wide match does not run on the PR: the plan names it as "left to the train and to main" (**Wide plan**) |
  | batch | before a batch is committed; each push to `main` | ≤ 20 min | one build for each crate, then one step for each debug test binary that is not slow (kernel and ui included), in parallel lanes; clippy |
  | release | only at a cut | - | one step for each debug test binary and the `--ignored` heavy lanes in release |
- **Wide plan** (#3557). The quick plan of a PR runs the tests that are
  relevant to its diff. `cargo xtask gate quick --wide` also runs each group
  that the plan of the PR leaves.
  - The plan of a PR leaves a group in these cases only:
    - only the module name in the Gate maps matches the changed file, and
      it selects more than 40 suites;
    - the rule of #8915 selects each suite of `camcraft-app` and the
      `camcraft-ui` lib (a diff in `crates/app/src/commands/`, or of
      `posting*` or `post_*` in `crates/app/src/`);
    - a changed data file below `crates/<crate>/tests/` selects each suite
      of a crate with more than 40 suites. The suites that name the folder
      of the file run on the PR. Rust code (`.rs`) is no data file, also
      in a fixture folder: it selects each suite.
  - The plan prints each group that it leaves, with the count, the reason
    and the names of the suites. A group is never left without that line.
  - These always run on the PR: the changed and new tests, the lib tests
    of the touched crates, clippy, the named UI readers, the example
    catalog suites where a post or a toolpath changed, and each
    `SLOW_BINARIES` suite that the wide plan selects.
  - A changed file below `src/` of `geometry` or `cl` selects by Gate map.
    These give the batch plan, also in the wide run: a source file of these
    two crates that no Gate map names (a crate root too), each other file
    of these two crates (their `tests/` and their `Cargo.toml` too), and
    the `Cargo.toml` and `Cargo.lock` at the root, `.cargo/` and the
    toolchain file.
  - The `Cargo.toml` of a different crate does not give the batch plan. It
    selects each suite of that crate.
  - The wide plan runs before each merge to `main` (**Wide run**): one time
    for each train, on its head, and one time for each PR that merges
    outside a train, on its final head. The one exception is the class
    SMALL (**Test class**).
- **Test class** (maintainer's decision of 2027-01-01). Each job has one
  class. It says which tests run before the merge.

  | Class | The change | Before the merge |
  |---|---|---|
  | `SMALL` | only look, words, icons, translations or docs (the closed list below) | the quick gate, the **SMALL steps** and the counted review. No **Wide run** |
  | `NORMAL` | all other work | as now: the quick gate, the review, and the **Wide run** of the train or of the PR |
  | `SAFETY` | the **Safety floor**, and each `P1` | as `NORMAL`, with the evidence of the safety floor level (**Review tier**) |

  - **The coordinator sets it at the handout.** The order or the prompt to
    the worker has the line `Tests: <class> - <reason>`, and the worker
    copies it into the PR body. An agent that picks an issue itself sets
    the class. A job with no line is `NORMAL`.
  - **The class can only go up.** The worker, the reviewer and the merger
    each raise it when the diff calls for it, and say so on the PR. Only
    the coordinator sets it lower, before the counted review. A class never
    lowers what the diff calls for (**The class follows the diff**).
  - **`SMALL` is a closed list.** It goes by the kind of each changed line,
    not by the folder. A PR is `SMALL` only when all these points are true.
    The reviewer checks them on the exact head and writes one row for them
    in its table. The merger reads the diff again.
    1. Each changed line is one of these:
       - text in a Markdown file below `docs/` (not `docs/process/`) or
         `site/`, when no test and no code reads that file. Search the file
         name in `crates/`, `xtask/` and `site/tests/` to see this, and look
         for tests that read its whole folder. A template, a script and a
         configuration file are not text;
       - a translation in a catalogue file, not the code of `crates/i18n`;
       - a picture or an icon that no test compares;
       - in `crates/ui/src` or `crates/ui-kit/src`: a colour, a space, an
         icon or a word that the page shows, and the golden picture that
         the run of its test wrote. The reviewer runs that test.
    2. No other line of Rust changes: no condition, no number with a
       meaning, no field, no parser, no call, no test.
    3. It changes no value, default, unit or limit that the program reads,
       shows or sends.
    4. It changes no word of a warning, a refusal or a confirmation, and no
       word that names a side, a direction, a mode or a unit (Inside and
       Outside, Climb and Conventional), in no language. It changes no
       status text that code compares. It changes no colour or icon that
       stands for a warning, a refusal, an error, a plunge, a rapid or rest
       material.
    5. It is not a safety PR (**A safety PR is read from the diff**), not
       breaking, not a process PR, and it has no `P1` issue.

    In doubt, the PR is `NORMAL`.
  - **SMALL steps.** The quick plan of a small change can be empty. So a
    `SMALL` PR also runs the lib tests of `camcraft-ui`, of the crates in
    `crates/ui-kit` and `crates/i18n`, and the site tests, on its final
    head. A step that says `SKIP` is not a pass. A train with only `SMALL`
    riders runs the same steps one time on its head.
  - The quick gate prints each group that it leaves. The author names these
    groups in the PR body, so that a red run on `main` has a first place to
    look.
  - **A red `main` from a `SMALL` PR.** The merger reverts the PR first. The
    repair comes as a new PR of the class `NORMAL`.
  - **The stop.** After two such reverts in seven days, no PR is `SMALL`
    until the maintainer decides again. The coordinator counts them and
    reports the second one to him.
- **The light lane** (#2569, #6194). `cargo xtask gate light` runs the light
  twins of the heavy tests, in release. It is a tool: no review runs it, of
  each level, and it is not a condition for "ready" or for a merge of a PR to
  `main`. The gates of a side branch sub-PR do not change (**Side branch**).
  A light
  twin is next to its full test, on a smaller fixture or a reduced set. The
  full test keeps its golden asserts and its pinned readings. An agent that
  runs it and gets a red result writes a note on the PR. The full heavy
  steps of the red twins run at the cut, in the cut gate. A local run never
  replaces the cut gate.
  - A twin has the ignore reason `light lane: ...` and the name
    `<full test>_light`. The gate refuses a twin whose file has no
    `#[ignore]`d full test.
  - A red light run prints the note: each red step, with the command of
    its full heavy step (`cargo xtask gate release --only "<crate> heavy:
    <target>"`).
- **Heavy lanes at review** (#2568, #3556). A review runs small targeted
  tests. It does not run the full heavy lanes.
  - At review a PR needs these test results on its final head, and no more:
    - its own pinning tests;
    - the touched test binaries (the quick plan, `cargo xtask gate quick`).
      The author runs them. The reviewer reads the record and does not run
      them again (**A review runs each test one time**);
    - the example catalog suites by name (`example_catalog*` of
      `camcraft-app`), where a post or a toolpath changed.
  - A result on a head that the final head follows in class SAME or
    MECHANICAL counts for the final head. For class DELTA, the delta
    review runs again on the final head the pinning tests of the PR, each
    step of the quick plan for a binary of `SLOW_BINARIES` that the files
    of the hand-resolved hunks map to, and each other run of this list
    that those files call for. Under the safety floor (**The class follows
    the diff**) that includes the targeted heavy step of a `P1` PR. For
    the other binaries the quick gate of the earlier head counts.
  - A train gets the wide plan one time, on its head, and each PR that
    merges outside a train gets it on its final head (**Wide run**). A
    safety train also gets the pinning tests of its riders and the targeted heavy step of each `P1` rider, one time, on the
    train head (**Train check**).
  - The safety floor level of the **Review tier** adds evidence rows to
    these results: a named mutation, and the catalog suites in each case.
  - No PR gets the full heavy lanes. A diff that reaches a heavy lane is
    not "not ready" for that reason. No PR is "owed heavy".
  - The full heavy lanes run only at the cut, in the cut gate on the cut
    runner.
  - A `P1` PR under the safety floor (wrong output) gets one targeted heavy
    step: the named heavy tests of the changed code. Run the step of the
    binary that holds them: `cargo xtask gate heavy --only "<crate> heavy:
    <target>"`. It never gets the whole lane. The author runs it on the
    final head before the PR is flagged ready, and the PR body names it
    with a record of that head: the run URL, or the gate log line with the
    head SHA. A `P2` or lower PR gets no heavy step.
  - `cargo xtask gate heavy [--base main]` maps the diff to the heavy lanes
    that it reaches, and `--dry-run` prints the reach. The reach follows the
    dependencies between our crates: a change in `motion` reaches the `app`
    heavy lanes. The command and its wave form (#3460: `--covers <PR>:<head
    sha>` and the `<!-- heavy-wave: <tree hash> -->` record) stay as tools.
    They are not a condition for "ready" or for a merge.
  - The review comment lists the steps that ran and their results. "Not
    run" is never a pass for a step that this rule requires.
  - **Owed heavy result** (#3467) is retired (#3556). A review never writes
    "owed to the wave run", and no merge waits for a heavy record.
  - The release tier at the cut stays the final check: the tagged tree is
    exactly the gated tree.
- **Test the change, not everything.** The tests that pin a fix prove it.
  Run them one by one: `cargo xtask gate test <name> [--crate c] [--binary b]
  [--exact]`. Run a full suite only when the change touches what that suite
  covers. Run the full set only at a release cut.
- **Gate job budget** (#2814). The default is the available CPU count from
  `std::thread::available_parallelism()`, with a floor of 2 and a cap of 64.
  If CPU detection fails, the default is 2. `CAMCRAFT_GATE_JOBS` overrides
  it with any positive whole number. The override has no floor or cap.
  A bad value uses the default and prints a diagnostic. The gate and its
  `--dry-run` plan print the budget and its source. Batch and release share
  the budget over at most `max(1, budget / 2)` lanes. Quick shares it over
  at most `min(4, max(1, budget / 2))` lanes, after its builds (#7764). A
  build, an isolated test, a UI step or clippy runs alone with the full
  budget.
- **Shared compile cache** (optional, sccache, #900): never export
  `CARGO_TARGET_DIR`, because it makes each worktree miss the cache. The
  `gate` skill has the setup.
- A gate subagent runs the gate and reports pass or fail for each binary
  with the failure output. The main session owns the code and the decision
  to commit.
- A test that takes more than about 60 s in debug moves to the heavy lane
  (its ignore reason names the lane), or gets a smaller fixture.
- Tests that measure geometry (envelope scans, full-precision projections)
  or generate over the large fixtures are `#[ignore]`d and run in release at
  a cut, never for each edit. A split must not lose coverage: the `#[test]`
  count before and after is the same, and the ignored set keeps its golden
  asserts.
- **Tests that start red use the known-fail marker** (#2567). A test that
  is red on purpose must not use a plain `#[ignore]`. Use
  `#[ignore = "known-fail #ISSUE | TARGET | FULL_TEST_NAME | PANIC_LINE_PREFIX"]`.
  Set `TARGET` to `lib` or an integration binary in the `kernel`, `motion`
  or `app` heavy lanes. Name the open issue and the full libtest name.
  Put `// known-fail-assert` immediately before the one expected failing
  assertion. The gate discovers the marker from the source. It pins the
  assertion location and a panic message line prefix.
  The release gate prints `SKIPPED (known fail, #N): <test>`, then checks
  the test alone. The gate fails if the test passes, its issue closes, or
  it fails for another reason. Both `cargo xtask gate release` and
  `cargo xtask release` check the issue state. If `gh` cannot read the
  state, the gate prints a warning and still checks the expected failure.
  Reviewers reject a test that starts red with a plain ignore. They check
  the issue, marker, assertion location and expected panic prefix.
- **Pixel snapshots are release-lane** (#255). The PNG goldens
  (`crates/ui/tests/snapshots/*.png`) are `#[ignore]`d and run only in the
  release tier. A PR never changes a snapshot PNG. The goldens are made new
  one time at the cut, in one commit on the release branch, after a human
  looks at the `.diff.png`. The structural twin
  (`crates/ui/src/egui_app/tests/structural.rs`) asserts in the default
  suite what a snapshot guards: AccessKit labels, roles, enabled state,
  window presence, and the text and coarse position of the painted strips.
  A UI change updates those assertions, not the PNGs.
- **A UI refit PR keeps its tests** (#1953). A refit PR (a new look, chrome
  or layout) changes one page or one component, and that page's tests.
  - A behaviour test asserts labels, roles, enabled state and commands. It
    does not assert a position, a size or a colour.
  - Each page and window has one named layout test,
    `crates/ui/src/egui_app/tests/page_layout.rs` (`layout_page_<page>`,
    `layout_window_<window>`). The refit PR of that page updates it.
  - The PR is not ready while a UI test that it touches is red, ignored or
    deleted. The `#[test]` count of `crates/ui` does not go down.
  - The quick gate of the PR runs the `camcraft-ui` lib tests. No refit
    failure waits for the cut gate.
- Add headless tests for toolpath generation (golden CLFile and G-code
  outputs in `tests/golden/`), stock simulation and post processing. Add fuzz
  tests for the geometry importers and the toolpath generators: degenerate
  input must give an error, never a crash or a hang.
- **2D toolpath shape-mask tests** (`crates/motion/tests/common/shape_mask.rs`):
  compare a generated `Toolpath`'s swept disc footprint against the expected
  `Region` (overcut, leftover, progressive rim engagement, symmetry, stock
  extension) and write an RGB diff PNG on failure (do not commit the PNG).
- **GitHub Actions minutes are budgeted** (3000 each month; Windows counts
  2x, macOS 10x).
  - Nothing runs on a PR trigger.
  - A `push` trigger is permitted only on `main`, and only for a workflow
    whose jobs run on a self-hosted runner (`post-merge.yml`).
  - Never add a `push`, `pull_request` or `schedule` trigger without the
    maintainer's approval (with the coordinator group on: **Council stands
    in**, all votes and 20 minutes).
  - Never add a trigger that a fork PR can start to a workflow whose jobs
    run on a self-hosted runner. A fork PR must not run code on the
    maintainer's machine.
  - Never approve the workflow run of a fork PR that adds or changes a file
    in `.github/workflows/`.
- **The cut runner**, **The post-merge gate** and **The PR test runner**
  are self-hosted. The `runners` skill has their installation, labels and
  safety rules.
  - `cut.yml` runs `guard`, `verdict`, and `tag` on `[self-hosted, camcraft-cut]`, and runs the `gate` stage in one job for each entry of `CUT_GATE_RUNNERS` (unset: `[self-hosted, camcraft-cut]` alone; #3253, #5153). Only the maintainer sets `CUT_GATE_RUNNERS`. Each lane may name only `[self-hosted, camcraft-cut]` or `[self-hosted, camcraft-post-merge]`, never `camcraft-pr-test` or a GitHub-hosted runner; `guard` refuses any other entry and more than 16 lanes. A runner with `camcraft-cut` can also have the post-merge and PR-test labels. When `CUT_GATE_RUNNERS` has one lane on `camcraft-cut`, one cuts and the others serve `main` (#5684); when it shards across `camcraft-post-merge`, those runners are held for the gate and `post-merge.yml` runs on `main` wait until they are free (`runners` skill).
  - `post-merge.yml` runs the batch tier on each push to `main`, on the
    runner label `camcraft-post-merge`.
  - `pr-test.yml` (`workflow_dispatch` only) builds and tests a PR for a
    review, on the runner label `camcraft-pr-test`. Only the PR-reviewer
    agent starts it, after it read the diff, and only for a collaborator's
    PR. If no run completes, the review builds locally or says "not built".
    It never says "pass".
