## #6433 - Credit proved faced prior stock in 3D Pocket reach preflight and verify

**Decided.** Credit prior top-stock removal in 3D Pocket reach preflight
(`crates/app/src/operation/generate/run_job.rs`) and avoid false raw-stock
backstop convictions in verify (`crates/sim/src/verify/{prior,engine,reach,sample_batch}.rs`)
only when earlier operations in the same setup mathematically prove every point
of the stock footprint lies at or below the credited height:

- `stock_sim::sure_top(dex, bounds)` (`crates/sim/src/stock_sim/sure.rs`):
  requires the sure dexel grid to cover the full requested XY bounds (never
  clamping) and scans every cell overlapping those bounds, including partial
  edge cells. Fails closed (`None`) on laid cylinders, bad spacing, empty
  grids, or any unknown (`NaN` / `+inf`) column.
- `stock_sim::sure_box_top(ops, bounds, raw_top)` + `cap_finite_top`:
  proves exact continuous full-span planar coverage by upright straight cutting
  passes lifted to each tool's rim (`rim_rise`), refusing any edge sliver or
  inter-lane gap wider than `1e-9 mm`. Applied in `PriorPlan::simulate` /
  `simulate_sure` only for same-setup analytic box stock so ceil-overhang edge
  cells (`dy = 44.1`) do not hold phantom raw stock when a Face pass cleanly
  covered the entire box, while real slivers and border ridges stay standing.
- `pocket_reach`: checks raw stock first; only on refusal with analytic stock
  above the part does it lazily evaluate `verify_prior.simulate_sure()` and
  `sure_top()`. When prior removal is not proved/credited, the refusal keeps
  telling the user that unproved/partial prior stock removal was not credited.
- Verify (`prior.rs`, `engine.rs`, `reach.rs`, `sample_batch.rs`):
  computes one O(1) `sure_top` global ceiling on the prior grid. Straight
  moves (`m.arc.is_none()`) with finite endpoints above `global_top + z_tol`
  short-circuit `acquit_reach_by_prior` (vertical arcs still sample
  `reach_points`); `close_moves` skips the stock-only `hidden_in_annulus`
  backstop only on upright, non-turning, non-rotary, non-cycle moves where
  every sampled point clears `global_top + z_tol`, leaving `build_discs` and
  `scan_plane` untouched.

**Why.** On real parts with top facing allowance (e.g., 1 mm over the part) and
a wider-shank cutter whose flute clears the finished part depth but not raw
stock height, `pocket_reach` previously refused `"cannot prove shank clearance"`
even after an earlier Face operation removed the allowance, and `verify` spent
heavy time in raw-stock `hidden_in_annulus` checks that prior acquittal would
clear.

- Using `simulate_sure` + `sure_top` guarantees we never credit an unproved
  centre-sampled cut or leave a sub-cell ridge unguarded.
- Keeping `sure_box_top` alongside `#6260`'s `simulate_sure` handles analytic
  boxes whose outer dimension is not an integer multiple of `dex.cell`
  (ceil-overhang partial cells outside the physical box) without relaxing edge
  coverage.
- Restricting the verify backstop skip to moves whose every sampled point
  clears `global_top + z_tol` guarantees equivalence with `acquit_reach_by_prior`
  and never silences a dipping band or standing wall.

**Dropped.**

- Reading the centre-sampled cut grid (`PriorPlan::simulate`) in `pocket_reach`:
  can miss a sub-cell ridge or unproved gap between lowered centres (#6224).
- Insetting `sure_top` bounds by half a cell to dodge ceil-overhang cells:
  would ignore a real uncut sliver sitting along the physical box edge.
- Crediting lateral XY clearance in `pocket_reach`: the 3D Pocket ladder only
  certifies cutter-radius clearance, not assembly clearance, so wider bands
  must still clear the effective material top at `Bottom of Part Z`.

**Cost to change later.** Low. `sure_top`, `sure_box_top`, and `cap_finite_top`
are self-contained helpers in `stock_sim::sure`, and `acquit_ceiling` is an
optional `Option<f64>` passed into `verify` that defaults to `None`.
