## #6866 - The machined area of an indexed (3+2) op draws on its tilted plane

**What was decided.** The fill and the outline of a selected op, the
Boundary group's area preview, and an open boundary's end squares and
side arrows stand on the op's own tilted plane, at its region level
(`region_z`, where the height planes stand). `region_of` keeps returning
the world-XY shadow of the local region. The viewport lifts each shadow
point back onto the tilted plane (`RegionPlane::lift` in
`crates/ui/src/region_plane.rs`). The local plane the shadow is cast
from has one source, `operation::region_shadow_plane`, which
`region_turn_of` now calls too. The open-boundary chain is already in
the draft's local plane, so the squares and arrows map through the
draft's frame (`height_display::point`), and the arrows' side probe reads
the shadow region through the preview's plane. Each op reads its own
tilt; the cached fill key folds the plane bits in. An op without a tilt,
or with an upright one, draws exactly as before.

Two consequences, kept on purpose:
- A tilted op on a picked source (generation refuses it by name, and
  `region_of` draws no region for it) no longer draws its open runs flat
  in the setup plane. It draws nothing, as `region_of` already did.
- A tilted outline no longer stands in for the open draft's flat height
  rectangle (`shown_region_levels` keeps the flat levels only).

**Why.** The issue asks for a display fix that agrees with the height
planes, with the toolpath unchanged. Lifting the shadow keeps every
existing input as it is: the region, its fill id, its triangulation and
the preview's cached triangles. No generation, verify or post law reads
the changed code: `region_shadow_plane` returns the same value the two
inline expressions it replaces returned.

**Considered and dropped.**
- Return the local region from `region_of` (or a new local accessor) and
  map it with `to_world`: a second per-frame region read and a second
  memo, for the same points the lift gives.
- Cast `region_of`'s shadow from the fold level instead of the setup
  height: it changes the world region other readers take
  (`circular_fit_of`, the app's tilt tests), so it is not display-only.
  The draw does not depend on which plane the shadow is cast from, as
  long as the lift reads the same one, which is why the plane has one
  source.
- Recompute the shadow plane in the UI: a parallel copy of an app law.

**Cost to change later.** Low. If `region_of` ever returns the local
region, `RegionPlane::lift` becomes `to_world` and the shadow plane goes.
