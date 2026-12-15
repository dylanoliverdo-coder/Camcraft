## #5696 - a waterline rides the wall and the chamfered mouth of an opening the ball fits into

**What was decided.** The ring ladder of a 3D Finish (`finishing3d::rings::emit_rings_seamed`) rides the outer loops of each level's forbidden-center region, as before. For the waterline pattern it now also rides a hole of that region when the hole stands in open air. Two things decide it:

- **A wall or a chamfer under the ball** (`rings_opening::on_a_wall`). One of 16 sampled stations of the hole's loop rests on a face that is not a flat: its nearest facet is met along that facet's own normal (cosine 0.99 or more), and the facet's normal stands no higher than 0.95 in Z (`WALL_MZ`).
- **The column law, at every station.** A hole that is kept is column-trimmed whatever the caller asked: a center reached down a clear column (`column_clear`, the entry law's own test) came through air and touches the surface from outside. A kept hole with no clear station left after the trim is discarded, and it is not counted as a refusal.

**Why.** The free space over a pocket is a hole of the forbidden-center region, the same as a wavefront buried in the solid's own material. The ladder dropped every hole, so a waterline made no ring on the walls of a pocket the ball fits into, and picking the chamfer round a pocket's mouth was refused as "nothing to machine". The column law tells the two apart: a buried wavefront has no station under a clear column, because every column over it leaves through the solid's own skin.

**With #5643 (inside walls refused by name).** `main` moved the choice of the loops into `ring_holes::outer_loops`, which refuses a level for a kind that rides the outside only (`inside = Some(kind)`, the 5-Axis Contour) when an inside wall is open from above. `rings_opening::level_loops` keeps that law as it is for such a kind: no hole is ridden, and the refusal stays. Only the plain ladder (`inside = None`) rides the holes on a wall, and only for the waterline pattern. Chosen because each side keeps its own pinned behaviour; dropped: riding the walls for the outside-only kind too, which would turn the #5643 refusal into rings that its kind does not promise. Takeover of 2026-12-10, `uma-tbacon · mkinney`.

**Considered and dropped.**
- Every hole that answers the column law, for every pattern. This was the first cut. Its own tests went red then green, but it moved five pinned paths of the rasters' ring tail over plates with holes (`finish3d_holes`, `finish3d_gaplink`, `finish3d_waterlines`): the ball was sent to lean on the rim of holes it cannot enter, and hops appeared between the holes. So the rasters keep their outer rings, where a hole is the raster's own to cross or hop (#2431), and a ball that only leans on a rim or a lip gets no ring.
- A sample of the stations asked for a clear column before the trim (one of 8). It decided nothing the trim does not decide, and it could only lose a ride: an opening whose open part fell between the samples was dropped whole. Under lids that leave a mouth 8 wide, a pocket was ridden with the mouth at X 26..34 and not at X 24..32 or X 28..36.
- A refusal note for a hole left with no clear station: such a hole was a buried wavefront after all, and a note there would say something on every model with one.

**Not covered.**
- The ring tail of the raster patterns: an opening there gets no ring, as before.
- A hole whose wall contact lies only between the 16 sampled stations: it is not ridden, as before.

**Cost to change later.** One predicate and the loop choice (`level_loops`), `crates/motion/src/finishing3d/rings_opening.rs`, and its one call where `emit_rings_seamed` gathers a level's loops. The five tests of `crates/motion/tests/finishing3d/finish3d_cavity_rings.rs` pin both sides: a pocket's walls and a chamfered mouth are ridden, and a pocket under lids is ridden through its mouth wherever the mouth is; a hole the ball cannot enter and a void under a lid are not. `rings_opening_tests.rs`, inside the crate, pins the trim of a kept opening on the ladder that is called with the trim off: a pocket half under a lid is ridden on its open half only.
