## #6452 - Direct downward-shadow and section-edge indices for whole-model 2D Contour depth ladders

**Decided.** Replace the per-height `camcraft_sim::slice::shadow_above` Clipper2
union in `crates/motion/src/machining2d/contour_depth.rs` with two spatial
indices built once per depth ladder / cached section:

- `ShadowIndex` (`crates/motion/src/machining2d/contour_shadow.rs`): extracts
  every down-facing facet (`n.z < 0`) once, indexes them in a 2D uniform CSR
  grid with per-cell `max_z` early reject, `max_z`-descending cell order, and a
  `large` overflow list for spanning facets. For each ring sample at `(p, z, need)`,
  each candidate triangle is clipped above `z + SHADOW_EPS` on the stack,
  rounded through the same 1 nm `SCALE = 1e6` convex hull as `Loop::convex_hull`,
  and tested directly by point-in-convex-polygon and segment distance.
- `IndexedSection` (`crates/motion/src/machining2d/contour_section_index.rs`):
  caches each sliced cross-section as flat segments (for `<= 64` edges) or a
  2D uniform segment grid (`dist2_seg`) paired with 64 1D Y-slabs for exact
  half-open even-odd ray-crossing containment (`Loop::contains_xy`).
- `Sections::clear` still calls `self.at(z)` (`material_above_of`) before
  `self.shadow.clear`, preserving `#3518` fail-closed unread-section semantics.

**Why.** On dense filleted or curved STEP meshes with hundreds of distinct Z
vertex heights, whole-model 2D Contour depth probing previously rebuilt a full
Clipper2 polygon union of every down-facing triangle above each probed height
(`O(H * F log F)`) and then brute-force scanned every edge of every dense
section loop (`O(H * P * E)`). Profiling showed >80% of generation time in
`shadow_above` and most of the remainder in `clear_of`.

- Direct clipped-triangle testing avoids Clipper2 polygon boolean unions
  entirely: a point is clear of the union of convex triangles iff it is clear of
  every individual triangle. Because the old path decided on a Clipper2-rounded
  union while `ShadowIndex` tests exact hull distances, `ShadowIndex` agrees
  with `slice::shadow_above` except within about 1 um of `need` (well inside
  `LEGAL_SLACK`, 0.008 mm), and keeps sub-grid sliver tips that the Clipper2
  union drops (stricter, never gouges). At `need == 0`, each clipped hull is
  treated as closed (conservatively vetoing hull-boundary points rather than
  using half-open ray parity).
- The 1 nm `SCALE = 1e6` convex hull matches `Loop::convex_hull`'s sub-micron
  sliver rejection per triangle, and `SHADOW_EPS = 1e-6` bounds padding covers
  0.5 nm rounding conservatively so no gouge false positive can occur.
- `IndexedSection` keeps exact `clear_of` semantics while cutting dense-section
  checks from linear edge scans to `O(1)` local cells and Y-slab crossings.

**Dropped.**

- Approximating shadows with a 2D heightfield / Z-buffer raster: introduces grid
  quantization error that could miss thin overhang lips or shift legal depths on
  existing catalog parts.
- Caching or coarsening the `vertex_heights` flank probe schedule: would risk
  skipping a real overhang step between probed Z planes.
- Changing `camcraft_sim::slice::shadow_above` itself: other callers need an
  explicit 2D `Region` polygon; `contour_depth` only asks a boolean clearance
  predicate.

**Cost to change later.** Low. `ShadowIndex` and `IndexedSection` are private
to `crates/motion/src/machining2d/` (`contour_depth.rs`); `slice::shadow_above`
is unchanged and remains the reference oracle in unit tests.
