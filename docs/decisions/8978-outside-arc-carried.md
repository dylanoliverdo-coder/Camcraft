## #8978 - An Outside contour with an arc goes across over carried stock

**Decided.** Tests only. The rapid of this issue goes over the carried stock
since `8d2aa0eb2c` (#9038): `wall_arc_push` goes across at `lift_plane`, not
at the retract plane. `cac48b2790` (#8840) alone did not repair it. The two
jobs of the issue and a grid of 144 Outside jobs with an arc now have a pin.

**No new salt.** The scoped salt of #9038 (`stamp_9038`) covers each 2D
Contour that can have a wall side with an Arc entry or an Arc transition. It
came to `main` in the same merge as the repair (`bdc7f91163`, PR #9058). So a
saved path of this class reads `Stale` once already.

**Dropped.** A second salt for this issue: each such path would be made again
with no change in it.

**Cost to change.** Low: one test file.
