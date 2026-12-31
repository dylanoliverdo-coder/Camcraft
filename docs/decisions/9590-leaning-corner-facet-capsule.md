## #9590 - Continuous facet-capsule check for `SlicedStock` rapids

**Decided.** When the station march and the 2D outline capsule backstop pass a
rapid on a stock whose sliced outline can miss metal (`SlicedStock`), law (d)
now runs a continuous facet-capsule check (`verify/sliced_stock_capsule.rs`) over
the swept capsule of radius `d` (and over the disc of a vertical rapid down):

- Candidate facets from the stock's XY bins are clipped to `z >= low` and to
  the strip rectangle enclosing the capsule. Clipped triangles that enter the
  capsule and rise above `low + cutter.lift_at(min_rho) + GRAZE` are kept,
  with per-square plane-gradient Z bounds (`min_z_in_square`, `max_z_in_square`;
  full `[min_z, max_z]` for near-vertical facets) so gentle faces under a
  conical drill or ball lift prune immediately.
- Prior cuts past the outline use the same `gouge_tol` radius slack as
  `rapids_capsule` (`r = tool.radius + gouge_tol` when finite), so chordal
  seams `<= gouge_tol` (0.005 mm, 0.01 mm at `gouge_tol = 0.01`) stay clear
  while a wider `2 * gouge_tol` (0.02 mm) uncut ridge is held because no single
  slacked cut covers the leaf square straddling the midline.
- Each kept triangle is probed at its centroid first, then a bounded quadtree
  (`min_half = 0.0025 mm`, `max_squares(len)` budget, `crate::stop::requested()`
  check) subdivides the remaining area while pruning squares wholly cleared by
  an earlier cut chord (including model islands) or wholly below an overhang
  (`below.is_finite()`). At a terminal leaf (`half <= min_half`) that is not
  cleared by a cut, any candidate triangle clipped to the square that still
  enters the capsule above the cutter surface outside the 2D outline fails
  closed (`true`), so sub-leaf corners cannot be dropped silently.
- The scoped salt in `crates/app/src/operation/stamp_9360.rs` moves from
  `rapid-metal-past-outline-9360` to `rapid-metal-past-outline-9590` so paths
  cached before this repair read Stale once.

**Why.** The station march samples at spacing `d / 8` with 16 points on the rim,
so a sharp corner of a leaning, turned block could pass between stations or rim
samples up to 1.5 mm inside a 50 mm tool. Clipping candidate facets to `z >= low`
and the strip rectangle keeps clear hops, hops over the corner, and hops cleared
by a drill point's lift fast (`O(facets)` broad-phase reject), while the
centroid probe and quadtree catch sub-step corners without losing acquittal for
channels opened by earlier cuts of the same operation.

**Dropped.**

- Finer station or rim sampling: still leaves gaps for wide tools and adds
  cost to every rapid.
- Distance to facets at flat height `low` without `cutter.lift_at` or `rest`:
  would reject a drill whose conical point clears the corner and would reject a
  hop through a channel that an earlier cut of the same operation opened.

**Cost to change later.** Small: one sibling module
`crates/sim/src/verify/sliced_stock_capsule.rs`, two call sites in
`crates/sim/src/verify/rapids.rs`, and the salt string in `stamp_9360.rs`.
The stamps of three catalog operations are updated for the salt: "Tilted pocket"
of `multiaxis/indexed`, "Bore finish" of `turning/bushing`, and "Taper finish"
of `turning/taper-finish`. Their paths and programs do not change.
