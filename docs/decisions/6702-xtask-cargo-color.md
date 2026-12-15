## #6702 - last red xtask steps: plain cargo output for the gate logs, and one site input

**What was decided.** Three changes in `xtask/`. No product code changes.

- `direct::cargo` starts each gate cargo call with `CARGO_TERM_COLOR=never`.
  The gate reads the step log as plain text (`select::log_failed` looks for a
  line that starts with `error:`; the tests look for `Finished`). The
  post-merge job sets `CARGO_TERM_COLOR: always`, so cargo put ANSI codes in
  front of these words. The build was correct, but the text did not match.
- The fixture helper `seed_tests::cargo` sets `CARGO_TERM_COLOR=never` on its
  own cargo call, for the same reason (`Fresh seeddep`).
- `site_step::INPUTS` gets `crates/app/tests/first_4axis_part_right_side.rs`.
  `site/tests/test_first_4axis_part.py` names that path.

**Why.** The order of the maintainer session asked for the colour setting on
the nested cargo of the xtask fixtures. The direct-run and build-stop fixtures
do not start cargo themselves: they run the gate (`exec::Run`), and
`direct::cargo` starts the cargo. A test cannot change the environment of that
child without a change of the process environment, and a change of the
process environment in a test that runs in parallel with other tests is not
safe. So the setting is in `direct::cargo`, the one place where a gate step
starts cargo. It also makes `--failed` find a red build step on a runner that
forces colour.

**Dropped.** A change of `post-merge.yml` (remove `CARGO_TERM_COLOR: always`)
was dropped: it is a CI change, and it would leave the gate open to the same
fault on each other caller that forces colour. Assertions that strip ANSI
codes were dropped: `select::log_failed` is gate code, not a test, and would
still miss a coloured `error:` line.

**Cost to change later.** Low. One environment variable on one command, one
line in a fixture, one list entry.
