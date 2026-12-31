## #9436 - The Klartext post writes an XZ or YZ arc as chords (2026-12-28)

**What was decided.** `heidenhain-klartext.cps` writes an arc in the XZ or YZ
plane as `L` blocks along its chords. Before, it refused the program with
"only XY arcs are supported".

- The sagitta of each chord is at most 0.001 mm. The DIN/ISO post
  (`heidenhain.cps`, `verticalArc`) uses the same value. The points are then
  rounded to the coordinate decimals of the control.
- The last block is the end point of the arc record.
- The axis off the plane moves in proportion to the sweep.
- Each block has the feed of the arc.
- A chord that moves nothing on the written grid gets no block.
- An arc whose start radius and end radius differ by more than the arc
  tolerance of the machine (0.016 mm at most) is refused with the two radii
  and the limit. An XY arc has the same check.
- There is no limit on the number of chords. The step always follows the
  sagitta, so a large arc gets more blocks and never a larger error.

**Why.** The planner writes the entry Arc as one arc when the first cut is
parallel to X or Y, and as chords when it is oblique. The post accepted only
the second form. Thus a change of the climb setting could stop the post.

**What was dropped.**

- *Chords in the planner.* It would change the output of each post that
  writes G18 and G19, and the path would not be a true arc in the
  simulation.
- *`linearizeArcs = true` in the script.* The engine then also writes the XY
  arcs as chords. This post writes those as `CC` and `C`.
- *A circle block in the vertical plane.* It needs a different tool axis or
  a spatial arc. No source that we cite confirms the direction of rotation
  for it.

**What it costs to change later.** One function in one script. The tests in
`crates/post/tests/klartext/vertical_arc_tests.rs` and
`crates/app/tests/klartext_builtin/vertical_arc_entry.rs` pin the result.
