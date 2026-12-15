## #5943 - Multi-Axis Deburr rides convex corners

**What was decided**

1. *Outward mitre in `deburr_station` and `deburr_ride`.* Two neighbouring edge
   segments whose first admitted poses share one axis and break (setback and
   wedge angle) now join at their vertex when the run turns away from the tool
   (`Turn::Away`: `dot(tb, na) < -MEET && dot(ta, nb) > MEET`), extending both
   tip lines past the vertex to their intersection (`la >= -MEET && mu <= MEET`),
   bounded by one tool diameter (`2 * flank * sin(half)`). `Net.link` carries
   `Option<Turn>` and `Ride::joins` requires every pass setback to meet with the
   same `Turn`.
2. *Maximal concave sub-chains and wedge-bounded outward corners in
   `deburr_region::BreakRegion`.* Extracted `BreakRegion` out of `deburr_clear`
   to keep both modules under the 400-line ceiling.
   - Segments connected by `Turn::Toward | Turn::Straight` form maximal concave
     sub-chains (`concave_groups`). Within each sub-chain every piece enforces
     every `below` chamfer plane of that sub-chain, so concave corners retain
     the exact intersection (upper envelope) guarantee of `#5636`.
   - Across `Turn::Away`, the excused removal is the union of the two chamfers
     (lower envelope). Each outward corner piece intersects `own.section`,
     `other.wedge` (exact unit outward solid-face normals so `EPS` stays in
     millimetres for every wedge angle), and the corner slab `[0, chord]` past
     `a.end` and `[-chord, 0]` before `b.p`.
   - On `<= 90 deg` convex wedges this corner intersection is empty (the two
     segment prisms already cover the solid corner, and nothing outside either
     wall is excused). On drafted `> 90 deg` convex wedges it covers the flared
     corner ridge down to the lower chamfer plane without excusing obstacles
     outside either wall or past a free run end.
3. *Matching outward corner credit in `cl::EdgeBreakVolume`.* Extracted
   `joint_spans` into `crates/cl/src/cl/edge_volume_joint.rs`. Inward turns
   keep `#5636`'s exact higher-of-two-planes span. Outward turns intersect
   `past`, `before`, `inward(own, 0..=depth)`, and the exact unit solid wedge
   face slabs of both segments, granting union credit on drafted flared ridges
   while granting zero phantom credit outside `<= 90 deg` convex corners.
4. *Updated `a_run_ends_where_the_chamfer_plane_turns_at_a_corner`.* With
   shared-axis convex corners now joined, the flat 40 x 40 sheet at `lead_deg =
   0` rides in one closed mitred piece. The test now pins both behaviours:
   unjoined corners (`lead_deg = 10`, distinct axes per edge) still end each
   piece at the corner without dragging across a plane change, and shared-axis
   upright corners ride in one closed mitred piece.
5. *Scoped cache stamp salt (`#3704`).* `crates/app/src/operation/stamp_deburr.rs`
   adds `multiaxis-deburr-convex-5943` for `OpParams::MultiAxisDeburr` only, so
   a project saved before `#5943` reads `OpStatus::Stale` and refuses to post
   until regenerated while unrelated operations keep their stamps. A scoped
   salt is chosen over a `GENERATOR_OUTPUT_VERSION` bump: the bump would make
   the cache of every operation kind Stale for a change to one kind. The
   deburr salts live in one sibling module with one version (the count of its
   salts), so `stamp.rs` keeps one call and does not grow (review 6249425004).
   Dropped: a bump of `GENERATOR_OUTPUT_VERSION`; one more salt block in
   `stamp.rs`.

**Why**

- On a rounded convex outline (such as the outer boundary of `window_block(6)`),
  the upright cone at the end of a segment stands over the break of the next
  segment; without joining outward turns, `deburr_clear` refused all 32 corner
  and end stretches on the outline.
- A convex corner's removal is the union of the two chamfers (lower chamfer
  plane wins), never the intersection: enforcing `other.below` across an outward
  turn would reject valid material inside `own`'s chamfer, and excusing an
  unbounded corner box without both solid wedge faces would excuse obstacles
  sitting outside a convex wall below the top face.
- Bounding outward mitre extension to one tool diameter prevents needle-like
  near-180-degree convex reversals from flying arbitrarily far past the vertex;
  when the mitre exceeds the cap, the joint is declined cleanly and the two
  edges break separately.
- Keeping `BreakRegion` and `EdgeBreakVolume::joint_spans` on the same exact
  unit wedge-face halfspaces ensures the stock verdict (`credit_breaks`) agrees
  with the cut across rounded, sharp, mixed concave/convex, and drafted convex
  loops (0 gouge cells after credit).

**Considered and dropped**

- *Roll a circular arc around convex corners instead of extending to a mitre.*
  A rolling arc changes the emitted move grammar (`MoveKind::Arc` with tilted
  poses, which `cl` refuses for non-vertical axes) and needs a new swept arc
  clearance check. Mitred straight moves reuse the proven swept-prism clearance
  and work identically for upright and tilted shared-axis runs, with the
  one-diameter cap preventing long spikes on needle reversals.
- *Leave outward `joint_spans` empty in `EdgeBreakVolume`.* Sufficient for
  vertical-wall `<= 90 deg` convex corners (where `column_spans` covers the
  solid), but convicts the flared corner ridge on drafted `> 90 deg` convex
  walls where solid material sits past both segment end planes (36 gouge cells
  up to 0.654 mm deep on the 100-deg drafted frustum at 0.05 mm lattice).
- *Unbounded outward corner box (same cross-slab formula as inward turns,
  without `other.wedge`).* Would grant phantom credit in `EdgeBreakVolume` and
  excuse obstacles in `BreakRegion` in the air quadrant outside a convex corner
  below `top_z`.

**What it would cost to change later**

- Outward mitre bounds live in `deburr_station::meet` (`max_ext`); changing the
  cap or adding arc roll-around touches `deburr_station`, `deburr_ride`, and
  `deburr_clear` together.
- Any widening of the excused corner region in `deburr_region::BreakRegion` must
  be mirrored in `cl::edge_volume_joint::joint_spans` so clearance and the stock
  verdict stay identical.

## Refresh on main with #5638 (2026-12-10)

**Chosen:** main moved the Multi-Axis Deburr salt from the #5636 salt to
`multiaxis-deburr-runout-5638` (one salt in force, not a list). The merge
keeps this PR's `stamp_deburr` module and makes `ERAS` one salt per saved
era (`""`, #5636, #5638, #5943). A digest writes only the salt of its own
era, so `at_version(v)` gives exactly the stamp that a document of each
older era carries (0, 1 and 2 are the eras that main shipped).

**Why:** a cumulative list (5636 + 5638 + 5943) would make the test seam
digest for the #5638 era differ from the digest that main writes, so the
stale-load pin would test a stamp that no saved file has.

**Dropped:** keep main's `DEBURR_SALT_ERA` seam in `stamp.rs` and change
its constant to the #5943 salt. It works, but it drops the module that
this PR extracted and its per-era seam.
