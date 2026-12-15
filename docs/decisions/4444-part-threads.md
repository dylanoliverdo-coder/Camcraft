# #4444 part 2: the parts of one generation on the shared pool

Date: 2026-12-10. Taken unattended by worker-4444-threads-1 (sn3ro contributor team).

## Context

Part 1 of #4444 (PR #5686) gave the live progress and Cancel. Part 2 asks for threaded
work inside one path kernel operation, one shared thread pool with a limit, a serial browser
build, and the same output for 1 and N threads.

On main (d1ba0ecb7) the path kernel plans no operation yet: under `CAMCRAFT_PLANNER=new`
`check_engine` refuses each of the 16 phase-1 kinds, and `camcraft-pathkernel` has only stage
types and laws (`kernel_region.rs`: "No old planner calls it"). So no kernel operation has Z
levels or region pieces to split yet.

## Decision

1. This slice adds the primitive the kernel recipes call: `camcraft_motion::parallel::map_parts`
   (and `map_parts_with` with an explicit limit). It does not change any planner, so the
   output of every operation is unchanged. A kernel recipe (K6 kind PR) calls it on its list
   of independent parts. A stage that reads an earlier part (remaining stock) stays serial.
2. The pool is rayon's global pool, the one the batch generation in
   `crates/app/src/commands/operation/generate.rs` uses. A batch and the parts of one
   operation share it through rayon's work stealing, so there is no second pool.
3. The limit: `set_part_threads(n)` per process (0 = pool size, 1 = serial). Inside one call
   the parts are cut into at most `n` contiguous groups, one task each.
4. The laws (pinned in `crates/motion/src/parallel_tests.rs`): results in input order; the
   refusal of the lowest failing part, for any thread count; a panic gives one refusal
   (`PART_PANICKED`) and no toolpath; the caller's cancel flag and progress sink are installed
   on each worker, so Cancel stops the parts and the steps count on the caller's reading.
5. wasm32 runs the parts serially on the caller's thread (`effective_threads` gives 1).
6. Crate placement: rayon goes into `camcraft-motion`, not `camcraft-pathkernel`. The kernel
   stays geometry-only (`docs/decisions/4407-pathkernel-dependency-edges.md`). rayon is
   already a workspace dependency (app, kernel), so `Cargo.lock` gets no new package, only
   the motion entry's dependency list. No new `camcraft-*` edge.

## Left for later (stays on #4444)

- Calling `map_parts` from the first kernel recipe that has independent parts, and the
  1-thread / N-thread equality test on that recipe's fixtures.
- Generation times for 1 thread and N threads on the large fixtures (needs that recipe).
- A user setting for the limit: not needed until a recipe uses it.
