## #17 - Thin-wall, thin-island, and open-bay adaptive roughing

**What was decided**

1. **Dedicated modular thin-wall adaptive planner (`crates/motion/src/machining2d/adaptive/thin/`)**:
   When an open-side adaptive level (2D `PassStart::Auto` / `PassStart::Outside` or 3D open-side roughing) contains thin protected features (ribs, narrow islands, tall webs, attached peninsulas) or open concave bays/channels, `pocket_hsm::hsm_passes` (via `pocket_hsm_thin::try_thin_aware`) runs `plan_thin_aware` at the level scope so opposing sides of thin features stay balanced in lockstep:
   - Exterior conformal wall-offset spirals (`part.offset(r + d_k)`) shrink symmetrically toward thin features while keeping full wall backing.
   - Open concave bays and narrow channels enter monotonically from open mouths using bi-directional non-crossing trochoidal front arcs (`trochoid::front_arcs`) and reserve backing (`>= max(1.8 * thr, 2 * w)`) across thin ribs separating channels.
   - A prospective `WallMap` (2D EDT + pruned Zhang-Suen medial ridge, morphological-opening thick-wall surface backing, wrap angle, and attachment monitor) checks standing stock and reserves diameter-supported half-moon support caps when needed, declining by name if an unbacked thin remnant still remains at the end of planning.
   - Each pass near a thin feature scales its cutting feed using both policy `cut_scales` and measured pass engagement (`section_feed_scale`), bounded in `[0.5, 1.0]`.
2. **Explicit `ThinOutcome`, feature-first screening, and scope budgets**:
   - `plan_thin_aware` returns `ThinOutcome::{NotApplicable, Planned(Box<ThinPlan>), Declined(String)}`.
   - Slices with `> 1,200` part vertices decline immediately by name before feature screening.
   - Below `1,200` part vertices, thin-feature detection (capped at `250,000` grid cells) and open-bay detection run *before* checking the full-resolution planner raster budget (`5,000,000` cells when `part_verts <= 250`, `2,500,000` cells when `part_verts > 250`). Thick simple parts return `NotApplicable` silently with zero spurious decline notes; genuinely thin/open-bay slices whose full `D / 120` raster exceeds the budget (e.g., very large plates or heavily-faceted bodies) decline explicitly with `"adaptive: thin-wall plan declined (...) - standard adaptive used"` and fall back cleanly to standard adaptive.
3. **2D & 3D wiring and explicit scope boundaries**:
   - `generate.rs` supplies `side.stock` whenever `rest.is_none()`, `ring_side::resolve` preserves `side.stock` directly for `PocketStrategy::Adaptive` (without `resolve_pocket`'s Auto-to-Outside ring promotion), and `pocket_hsm_start` threads `thin_stock` separately from `air_stock` so `PassStart::Auto` engages thin-wall awareness while keeping `air_stock = None` (and `pocket.rs` gates `stock_footprint` on `THIN_PLAN_NOTE_PREFIX`, keeping non-thin `PassStart::Auto` byte-for-byte identical).
   - 3D open-side roughing passes total operation wall height `(top_z - bottom_z).max(stepdown)` to every Z level (conservative slenderness across multi-stepdown thin walls).
   - Thin-wall planning is intentionally **not** invoked on `PassStart::Inside`, explicit pre-drilled hole seats (`seat.is_some()`), 3D wrap/seam levels, rest operations, `AdaptiveMethod::Trochoidal`, or keep-out (`avoid`) passes.
   - Accepted thin-wall plans preserve `EntryRoom` (slot 4) and are enabled by default when applicable (no separate opt-out toggle in `PocketParams` yet).
4. **Cantilever stiffness policy status**:
   - `ThinWallPolicy::with_stiffness` computes Euler-Bernoulli cantilever compliance and recommends Z height bands (`recommended_band_mm`), exercised by direct `plan_thin_aware` unit tests; production `PocketParams` currently invokes `ThinWallPolicy::default()` (geometry-only) until material stiffness is threaded into `PocketParams`.

**Why**

CamCraft's existing inward-first air-side adaptive planner clears one side of a thin rib or island before the other and peels off thin standing walls or peninsulas on the last cuts, or falls back to `OffsetRings` on open bays and tall narrow islands. Running conformal wall-offset spirals and open-mouth trochoidal channels at level scope eliminates peel events and reduces air travel while preserving CamCraft's contact-angle load bound, crossing-free invariant, and `golden_cl` determinism.

**What was considered and dropped**

- **Post-processing plain adaptive passes**: Re-ordering passes after generation cannot prevent one-sided thinning or isolated wrap singularities inside a single growth spiral; the geometry must be planned conformally from the start.
- **Unbounded thin-wall planning on every large/faceted STEP slice**: Running full-resolution `D / 120` raster + offset sweeps on 3,000+ vertex / 6M+ cell slices caused multi-minute overhead before declining; screening features on a 250k-cell grid first and capping full-raster cell count bounds worst-case overhead while avoiding spurious decline notes on thick parts.
- **Unconditional `stock_footprint` on 2D `PassStart::Auto`**: Setting `stock_footprint` even when thin-wall does not engage would alter air-entry behavior on existing non-thin 2D Adaptive golden tests; gating it on `THIN_PLAN_NOTE_PREFIX` keeps non-thin `PassStart::Auto` byte-for-byte identical.

**Cost to change later**

- Threading material modulus/force/deflection limits from `PocketParams` into `ThinWallPolicy::with_stiffness` (or adding a user opt-out toggle) is localized to `pocket_hsm_thin::try_thin_aware`.
- Raising the full-raster cell cap (or running the planner raster on a coarser grid for oversized parts) is localized to `adaptive/thin/plan.rs`.

**Provenance**

Clean-room public computational geometry (Held 1991; Felzenszwalb & Huttenlocher 2012; Zhang & Suen 1984; Stori & Wright 2000; Otkur & Lazoglu 2007; Held & Spielberger 2009; Timoshenko & Woinowsky-Krieger cantilever compliance) combined with our own 185-degree wrap / half-moon support-cap rules ported from our earlier open-source prototype. No vendor material consulted.
