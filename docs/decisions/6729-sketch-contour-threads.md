## #6729 - 2D Contour on picked sketch chains: the closed chains on the shared thread pool

Date: 2026-12-12. Taken by marcbritten (Claude Code session).

### Context

A 2D Contour on picked sketch chains with an explicit side (`can_group_natural` false) ran its closed chains one after another in `contour_sketch::generate_plan`. Each chain took 275 to 420 ms on a 9-hole test sheet (35 mm and 50 mm holes, 4 depths, the default lead). The other cores did nothing.

### Decision

1. The per-chain branch of `generate_plan` runs in two phases.
   - Phase 1: `camcraft_motion::machining2d::closed_first_passes` (`crates/motion/src/machining2d/contour_parts.rs`) runs each chain's region build, area controls and first contour pass as one part of `camcraft_motion::parallel::map_parts` (#4444 part 2). App gives it each chain's points, side and climb, and the area controls as a `Sync` closure.
   - Phase 2: one serial fold in chain order runs the code that was in the loop before, unchanged: the carried top and its re-run, `check_closed_path`, the stitch, the notes, the Do-not-touch skips and the refusal.
2. A part always returns `Ok`. The chain's outcome is a value in its slot, so `map_parts` never skips a later part. A refusal is such a value. A panic is caught in the part and is also a value: the refusal `PART_PANICKED`.
3. The grouped branch, the open-chain loop and the chain order (the stable sort that puts holes first) do not change.
4. The domain work is in the motion crate, beside `contour_avoid`. App keeps a thin adapter in `contour_sketch.rs`: it resolves each chain's side, builds the area closure from `apply_area_controls`, and runs the fold. No new file is in `crates/app/src`, and no new crate edge is needed (motion already uses `camcraft_sim::verify::AvoidSpec`).
5. A part that starts after a cancel returns `GenError::Cancelled` at once (`cancel::requested`, which counts no step). The 2D contour path has no cancel point of its own, so without this check each later chain would run its whole first pass after a cancel.

### Why

- The first pass of a chain reads only that chain, the area context, the operation's parameters and the Do-not-touch spec. It does not read the other chains or the path built so far.
- Each step that carries state stays in the serial fold, in the old order. So the path, its notes and the refusal are the same for any thread count. The 1-thread against N-thread tests pin this, and an order test pins the chain order.
- A refusal as a value keeps the serial rule "the first chain that fails in the fold decides". Without it, a first-pass refusal of a later chain could win over a fold refusal of an earlier chain (for example from `check_closed_path`).
- A panic as a value keeps the same rule. One change is intended: before, a panic in a chain with no earlier refusal left `generate_plan` as a panic. Now it is the clean refusal `PART_PANICKED`, the law of `map_parts` (#4444 part 2).

### Dropped

- Running the whole loop body as a part. The carried top is a `&mut dyn FnMut`, and the stitch, the skips and the first refusal carry state from one chain to the next.
- A child module of `contour_sketch.rs` for the helper (the first head of PR #6733). Its `use` lines named no world, project file, command, MCP or CLI, so it broke `docs/process/code.md` "`app` holds the document, nothing else" (review https://github.com/NeoTech/Camcraft/pull/6733#pullrequestreview-6314665846).
- Area controls computed in app before the parts. A closure keeps them inside the part, so they run on the threads and inside the panic catch.
- A new thread pool or a new limit. `map_parts` uses rayon's global pool and the process limit `set_part_threads`, the same as the batch generation.
- Computing the contour start (`contour_start::seat`) once per ring. Most of the default-lead time is the repeated `lead_fit::reseat` search, which runs once per depth with the same inputs. That is a separate change with its own review.

### Cost to change later

- Low. The fold is the old loop body, so a future change to the per-chain steps edits one place.
- A part does more work than before when an earlier chain refuses: the later chains still run their first pass, and the fold then drops the results. The output does not change. On N threads the extra wait is at most one group of parts, which is one chain when there are no more chains than threads. On 1 thread (the browser build) it is the sum of the later chains' first passes.
