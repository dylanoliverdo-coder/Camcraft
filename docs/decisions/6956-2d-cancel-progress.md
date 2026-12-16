## #6956 - cancel points and progress steps in the 2D generators

**Decided.**
- Each 2D generator announces its step count before its loop and counts
  one step at a cancel point (`cancel::check`) at the start of each
  iteration, as the 3D generators do (#5686):
  - Contour (`contour::emit_band`) and the contour with avoid surfaces
    (`contour_avoid_emit::emit_band_avoid`): one step for each ring of each
    level (the cut schedule of `plan_links`).
  - Face (`face::face_picked`): one step for each level.
  - Pocket, Offset 2D and the adaptive spiral
    (`pocket_emit::emit_pocket_passes`): one step for each level, in the new
    `level_walks::level_walks`. The pocket with protected items
    (`pocket_avoid`) has its own level loop: one step for each level there.
  - Adaptive trochoidal (`adaptive_troch::trochoidal_inside`): one step for
    each layout of each level.
- The count is always known before the loop, so each generator announces a
  total and the overlay and the Browser row show a percentage (O3 of #4444).
- A cancel returns `GenError::Cancelled` and no path. In the pocket, the
  ladder runs in a closure that the crossing-free retry calls again. The
  closure keeps the cancel in a cell, and `emit_pocket_passes` returns it
  before it reads the built path. Thus a cancelled pocket never posts a part
  of its path. A retry adds its steps to the total and to the count both, so
  the percentage stays true.
- A run that is not cancelled gives the same moves: a check reads a flag and
  changes no geometry.

**Why.** The issue asks for a stop within one level or ring and for a
percentage of a 2D job. The level and ring loops are the natural boundaries,
and their lengths are known before the loop.

**Dropped.**
- To change `levels::run_level_walks` to return a `Result`: it has ten
  callers (slots, bore, chamfer, circular, sketch trace and others) that are
  not in the scope of the issue, and `levels.rs` is over 400 lines. The
  pocket uses a copy of its five-line loop with the cancel point. The other
  ladder users keep the old function.
- A check in each row of the face or each pass of a pocket level: a level is
  the boundary that the issue names, and fewer steps keep the count small.

**Cost to change.** Low. A new boundary is one `expect` and one `check` in
the loop; the other ladder users can move to `level_walks` one by one.
