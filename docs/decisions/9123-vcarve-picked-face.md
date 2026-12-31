## #9123 - V-Carve of a picked face with a lower shape in it: an advisory finding

**What was decided.** A V-Carve on picks whose path goes round a shape that is
lower than the picked face gets one advisory finding, `carves_round_recess`.
It says that the path cuts the face and not the shape, and that the edges of
the shape are the pick that carves it. The path does not change, and the post
is not held.

The law reads the model (`machining2d::has_recess`). A hole of the region is a
recess where an up-facing facet in it goes under Top, and no up-facing facet
in it goes over Top. It is read only where the land of the region is at Top.

**Why.** The top face of a block with an engraved letter and the ground round
a raised letter give the same kind of region. The first is almost always a
wrong click, the second is a correct job. Only the model tells the two apart.
The finding is not a refusal, because the pick is a clear choice of the user.

**Overlap with #9120.** The issue recommends the law of PR #9120
(`machining2d::carving_shape`). That PR was not on `main` when this was
written, so this is a small law of its own, for picks only. #9120 refuses a
whole model as the source. When both are on `main`, the two laws can be joined.

**Gets the finding, and can be a correct job.** The ground round a blind hole,
a pocket, or a through hole with a countersink or a chamfer: each has a floor
or a slope under the face. The words are true for them, and the post is free.

**Still silent.**

- A Top that is not at the picked face (within 0.01 mm).
- A hole that has a floor under Top and also material over Top.
- A shape less than 0.01 mm deep.

**Dropped.**

- To refuse each face that has a hole: this also refuses raised letters.
- To give the finding for a whole model too: #9120 owns that source.
- A conditional version step of the project file, as #5447 has for its
  finding. An older build refuses a file with the new tag as unreadable, as it
  does for the findings `rest_material_left`, `beyond_reach`,
  `section_unjudged` and `groove_thread_pattern`.

**Saved projects.** Each V-Carve on picks takes a scoped salt (`stamp_9123.rs`)
and reads Stale one time. Without it, a saved path posts with no finding.

**Cost to change later.** Low: `vcarve/land.rs` and one call in
`vcarve_op::carve`. A change of its result needs a new salt.
