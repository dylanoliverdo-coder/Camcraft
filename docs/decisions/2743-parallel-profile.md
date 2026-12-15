## #2743 - Profile of Parallel 3D finishing: the ring ladder's level union is the hot path

**What was decided.** The profile is a stage profile, run from test code
(`crates/motion/src/finishing3d/profile_tests.rs`, three `#[ignore]`d
probes). No production code changes. The hot path is
`scan::level_region`, and inside it the `Region::union_all` of every facet
hull at each ring level. The proposed fix is to make that union cheaper
(see the draft fix issue below). This PR does not do that fix.

**Why a stage profile.** The host has no sampling profiler (no perf,
valgrind, gdb, samply or flamegraph), and installing one needs the network.
The probes call the pub(super) stages of `parallel_with_angle` one at a
time on the same mesh instance. One probe asserts that the staged run gives
the same move count as the generator, so the table times the real work.

**Conditions.** Release build. Pattern Parallel, angle 0, ball diameter 6,
tolerance 0.01, waterlines on. A synthetic height field with 2*n*n facets,
`z = 4 sin(0.21x) + 3 cos(0.15y) + 0.05x + 8`, over 60 x 60 mm: n=30
(cell 2, 1800 facets) and n=60 (cell 1, 7200 facets). This is not the
reporter's mesh. Run with `cargo test --release -p camcraft-motion --lib
profile_ -- --ignored --nocapture --test-threads 1`.

**Measured.** "Exp." is the growth exponent, log base 4 of t7200/t1800.

| Stage | 1800 facets | 7200 facets | Exp. |
|---|---|---|---|
| `parallel_with_angle`, whole | 20.40 s | 193.24 s | 1.62 |
| `build_sups` | 0.001 s | 0.003 s | 1.01 |
| `raster_pass` (march, plunge_support, bridge, order, emit_runs) | 2.34 s | 7.54 s | 0.84 |
| `ladder::levels` | 0.000 s | 0.000 s | - |
| `rings::emit_rings_with_trim` | 18.05 s | 185.47 s | 1.68 |
| inside the rings: `scan::facet_polygon`, all facets, all levels | 0.53 s | 1.86 s | 0.90 |
| inside the rings: `scan::level_region` (hulls + `Region::union_all`), all levels | 17.13 s | 182.92 s | 1.71 |
| inside the rings: `ring_holes::outer_loops`, all levels | 0.000 s | 0.000 s | - |

There are 44 levels at both sizes. At 7200 facets, `level_region` takes
95% of the whole job. Taking away the 1.86 s of hulls leaves about 181 s
in the union step (`Region::union_all` and the `Loop::new` checks before
it). That is the only part of the job that grows faster than linear. The
rest of the ring stage (column trim, arc fit, entry certification, walk)
is about 2.5 s at 7200 facets. The probe cannot reach it one at a time
(`rings_overhang` is private to `rings`), so it is not split further here.

The same 7200-facet mesh, timed in two runs, gave 193.24 s and 193.09 s.
The issue reports 13.2 s and 162.9 s (exponent 1.82) on its own mesh. This
field gives the same order and the same superlinear shape. The raster's
point scans (#2619's grid) take 4% of the time, which agrees with the
issue: the grid could not help, because the time is not in the point
scans.

**Dropped.** Timers in production code: they cost every user, and the
probe reaches the stages without them. A guess list of full-facet scans in
`rings.rs`, `raster_bridge.rs` and `gaplink.rs`: the measurement does not
point at any of them, so this document does not name them as findings.

**Cost to change later.** None. The probes are test-only and ignored.

### Draft issue comment (to paste on #2743)

Profile (stage timers from test code, release build, 1800 and 7200
facets of a 60 x 60 mm height field, ball 6, tol 0.01, Parallel with
waterlines): the whole job takes 20.4 s and 193.2 s (exponent 1.62).
`emit_rings` takes 96% of it at 7200 facets, and inside it
`scan::level_region` takes 182.9 s, of which about 181 s is the
`Region::union_all` of all facet hulls at each of the 44 levels and
the `Loop::new` checks before it (not split further; exponent 1.71).
The raster, the grid and `build_sups` together take
under 8 s. Full table: `docs/decisions/2743-parallel-profile.md`.
Proposed fix: <link to the new issue>.

### Draft fix issue

Title: 3D finishing: the waterline level union grows superlinearly (level_region)

Body: `scan::level_region` unions every facet's hull at every ring level
in one `Region::union_all`. On a 7200-facet height field that union and
the `Loop::new` checks before it (not split further) take about 181 s of
a 193 s Parallel job, and they grow with exponent 1.71 in the
facet count (#2743).

First split this 181 s between the `Loop::new` checks and the union
itself, so the fix aims at the right one. Proposed fix, cheapest first:
1. Skip facets whose zmax lies below the level z (the ball's lowest
   point) before they reach the union: they add no forbidden area.
   Facets above must stay, because a facet wholly above the ball still
   forbids its footprint (the shank, and the solid under it). This may
   already happen inside `facet_polygon` and `level_region`: check that
   first.
2. Union in a spatial tree: sort the hulls by a grid or Morton key and
   union them pairwise, so that each step merges neighbours with short
   boundaries (the pattern of `sim::verify::avoid_poly::union_all`).
   This is instead of one sweep over thousands of overlapping polygons.

Done means:
- The probes `profile_parallel_refined_field` and
  `profile_ring_levels_refined_field` (release) show the 7200-facet time
  and the growth exponent of `level_region` before and after.
  The target is an exponent at or under 1.2 and a 7200-facet job well
  under the 193 s measured here.
- Each region and each toolpath is the same as before: a pin test
  compares the new union with the old one on the height field and on the
  degenerate facets of `grid_tests` (the output-equality law of #2619).
