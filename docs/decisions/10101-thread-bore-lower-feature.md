## #10101 - Reject lower-feature walls below a through-hole thread exit

**What was decided.** For a through bore (`exit: Some(exit)`), grant vertical wall facets (`vertical_wall_reach`) only when they belong to the wall component connected across shared manifold edges (`thread_opening::wall_facets`) to seeds in the threaded span `[exit, top]`, rewrite internal through-hole `Thread` `Warning::Gouge` below the nearest hole's `floor_z` (when `hl.bottom` is unset) into `Warning::ThreadBreakThroughGouge` across upright, tilted part-source, stock-source, and `kept_rejudge` paths naming `set Break-through to 0`, and keep a scoped `#3704` stamp salt (`thread-bore-lower-feature-exit-10101`) with `ThreadBreakThroughGouge` on fold key `(249, false)`.

**Why.** A through-hole `Thread` grants its bore's drill wall along its vertical length so straight holes (including two-ring straight holes meshed with a seam at `exit`) post cleanly. A separate plate below the exit has no shared wall edge with the threaded bore in `[exit, top]`, so its wall stays refused even when `floor_z` sits slightly below the step or `plate_r` matches the bore; nearest-hole XY matching keeps blind-hole and stated-Bottom gouges as plain `Warning::Gouge`, and naming `set Break-through to 0` matches the UI's numeric field.

**Considered and dropped.**
- Checking only a standalone per-triangle Z band (`hi <= exit + WALL_BAND && lo < exit - WALL_BAND`) failed when a two-ring straight hole met at `exit` or when a lower plate sat just under `floor_z`; walking shared manifold wall edges from threaded-span seeds decides both with one rule.
- Matching on string suffixes in `posting_sim` alone would leave `verify`, NC simulation, `issues_card`, and `post_refusal` showing a plain `Gouge` without naming Break-through.

**Cost to change later.** Low and self-contained: `thread_opening::wall_facets` and `SolidIndex::hits_lo` own the edge-walk grant in `crates/sim/src/verify/`, and `ThreadBreakThroughGouge` follows `StockChamferGouge` / `StockDeburrGouge` with fold key `(249, false)`.
