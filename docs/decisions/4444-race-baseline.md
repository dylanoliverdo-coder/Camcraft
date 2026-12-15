## #4444 - slice S1: race pins, baseline facts and the owner's answers

Date: 2026-12-14. Taken by `worker · qsmits` for slice S1 of the reviewed plan of #4444.

### Owner answers (O1-O8)

The issue owner (qsmits) accepted the recommendation of each open owner question
of the plan. Later slices of #4444 follow them:

| # | Question | Decided |
|---|---|---|
| O1 | Regenerate All gets live progress and a real cancel in #4444? | Yes. |
| O2 | A thread-count setting in the UI? | No. The thread count is automatic. The programmatic limit (`parallel::set_part_threads`, `map_parts_with`) stays for tests and diagnostics. |
| O3 | Progress when the total is unknown? | The stage, the completed count and the elapsed time. A percentage only with an announced total. |
| O4 | Does Cancel keep the completed rounds of a batch? | No. A batch publishes all or nothing, as one undo unit. |
| O5 | Which edits make a running generation stale? | A change of the input stamp, the target identity, the previous state or the run ownership. A selection or presentation change does not. |
| O6 | The first extra memory allowance for parallel scratch? | 128 MiB, to measure and tune later. It is separate from the stock-cache budget of #6555. |
| O7 | Live cancellable generation in the browser? | No. The browser stays synchronous and serial. |
| O8 | Parallel work in the old 2D planners? | No. Their output stays the reference. |

The path-kernel questions (M1-M7) are the maintainer's. The maintainer answered them on
2026-12-14: he accepted the recommended option for each of M1-M7 (`Maintainer:` line on #4444,
https://github.com/NeoTech/Camcraft/issues/4444#issuecomment-7696458989). This PR does not
decide them.

### What S1 adds

Tests only. No production code changes.

- `camcraft-motion` lib (`crates/motion/src/parallel_tests.rs`):
  - `parallel_parts_really_overlap`: two parts on a pool of two each wait for the other to
    start, with a 10 s bound. A serial run fails the assertion. The existing
    `at_most_the_limit_of_parts_run_at_one_time` proves only an upper bound, which a serial
    run also passes.
  - `cancel_after_first_completed_part_stops_work`: the cancel flag is set by the first part
    after it completes, not before the call. With 1 and 4 threads, no other part completes
    and the result is `GenError::Cancelled`.
- `camcraft-app` test `generate_staged` (`crates/app/tests/generate_staged.rs`):
  - the helper `HeldWorker` (`hold`, `deliver`): a worker thread holds a staged job until the
    test releases it, so a test sets the order of edits and a late result with no sleep.
  - `a_result_held_on_its_worker_is_stale_after_two_edits_land_first`: A is staged and held,
    edits B and C land, A finishes late and is not current. The same hold with no edit lands.

### Baseline facts on main (already pinned, not changed)

- Serial against batch, cache and stamp: `threaded_batch_matches_the_serial_loop_bit_for_bit`
  (`crates/app/tests/operations.rs`) compares the path bytes and the operation record (with
  its stamp) of `RegenerateAll` and of the stepped `RegenerateBatch` against the serial loop.
  S1 adds no second copy of it.
- An edit then an undo makes a staged result current again (value contract):
  `a_result_is_stale_after_an_edit_a_generation_or_a_delete`.
- A cancel flag set before the call stops the job at its first cancel point:
  `a_cancelled_generation_refuses_with_no_path_and_never_reads_complete`,
  `the_callers_cancel_flag_stops_the_threaded_parts`.

### Known gaps (documented, not pinned as failing tests)

Each gap gets its regression test in the slice that closes it:

- `GenerateOperation::still_current` compares the previous operation record, cache and
  failure by name. It does not compare the live input stamp, so an edit of the tool or the
  stock alone does not make a held result stale. It does not compare the entity identity, so
  a deleted and re-created operation with the same values can take an old result. There is
  no run ownership, so a superseded run whose values return to A can land. Slice S2. (Read
  from `crates/app/src/commands/operation/generate.rs` by the plan; not exercised by a test
  in S1.)
- The batch worker runs `RegenerateRound::finish` without a cancel flag or a progress sink,
  and an abandoned batch is not signalled, so its jobs run to their end. Slices S3 and S4
  (work of #6955).
- `cancel::check` counts a progress step also when it returns `Cancelled`. New inner cancel
  points use `check_inner`, which counts no step.

### Why

The plan asks for the baseline before the fixes, so a later slice shows its change against
a known state. A test that asserts the current gap would have to be turned around by the fix.
A test that fails now would make the gate red. So S1 adds only assertions that hold before
and after the later slices, and lists the gaps here.

### Dropped

- Pinning the gaps as passing "today it is wrong" tests: rejected, see Why.
- A serial-against-batch test with a forced part-thread count: `set_part_threads` is a process
  setting, and `operations.rs` is over 400 lines and must not grow. The existing pin covers
  the comparison.
- A cancel raised from a second thread while a real job runs: no hook holds the real job at a
  cancel point, so the test would depend on timing. The motion pin covers a cancel during
  work with a cooperating closure.

### Cost to change

Low. The pins are tests only and the helper is local to one test file.
