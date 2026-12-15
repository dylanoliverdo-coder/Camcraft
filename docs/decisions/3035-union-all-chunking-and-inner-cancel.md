## #3035 - Tree-chunk Region::union_all and separate inner-loop cancel counter

- **What was decided**:
  1. In `crates/geometry/src/geo2d/union_all.rs` (called from `geo2d.rs` `Region::normalize` when `!parity`, i.e., `Region::union_all`), skip per-loop `EvenOdd` decomposition for strictly CCW convex single-turn quantized loops, keep each unit as its own `Paths64`, and when more than 512 units exist, sort by first vertex `(x, y)` and merge complete unit regions in tree chunks (`32` first round, then `8`) via `FillRule::NonZero`. Inputs of 512 units or fewer continue in one flat `union_subjects_64` pass to keep micro-vertex ordering unchanged on small/medium fixtures such as `first-continuous-4axis-part` and the dome `golden_cl` fixtures.
  2. In `crates/sim/src/stock_sim/columns.rs` (`above_strips`) and `dexel.rs` (`strip_loop`), collect raw uncut cell strip `Loop`s and fuse them in one `Region::union_all` call instead of calling incremental `Region::union` on every strip.
  3. In `crates/motion/src/cancel.rs`, add `check_inner()` with a separate `INNER_PASSED` counter for inner loops (`machining2d::adaptive::{morph, grow, rounds, air_rings}`, `finishing3d::scan`, `finishing3d::rings_overhang`, `app::rest::simulate_ahead`), while outer loops of the remaining generators (`flow`, `polar`, `geodesic`, `shadow`, `deburr`, `multiaxis::stamp`) call `check()`.

- **Why**:
  1. `Region::union_all` ran a single flat `union_subjects_64` pass over thousands of triangle-ball footprints per Z level (taking 26s out of 29s on a 4044-triangle mould core waterline test). Merging spatially sorted tree chunks of complete unit `Paths64` regions keeps outers and holes paired, guarantees termination in `O(log N)` rounds even when disjoint loops remain, and cuts waterline generation by >5x while avoiding O(N^2) incremental strip unions in `Dexel::above`.
  2. Existing pinning tests (`a_cancelled_morph_stops_with_no_path`, `generation_progress`) assert exact per-level `progress::step()` / `points_reached()` counts (`lofted == 2 * rings`). Routing inner-loop cancellation checks through `check_inner()` makes inner loops cancelable without mutating outer progress step counts.

- **Considered and dropped**:
  - **Flattening chunk outputs (`while paths.len() > 32`)**: dropped because a partial chunk output that contains a hole alongside an outer loop can split across chunks on the next pass, and 33+ disjoint loops cause an infinite loop.
  - **Calling `cancel::check()` inside inner loops**: dropped because every check increments `progress::step()` and breaks `morph` and progress pinning tests.
  - **Changing public generator signatures**: dropped per #3035 thread-local scope design.

- **Cost to change later**: Local to `geo2d.rs`, `columns.rs`, `dexel.rs`, and `cancel.rs`; easy to tune chunk sizes, sort keys, or add finer progress callbacks later.
