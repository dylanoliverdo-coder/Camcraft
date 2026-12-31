## #9085 - A setup that only probes does not stop the verdict on the cuts

### What was decided
`crates/app/src/stock_sim.rs::part_facets(world, plan_has_cuts)` counts the setups
of the program, and refuses a program whose setups hold the part differently. The
caller says if **its own plan** holds a cut:

- With a cut in the plan, a setup that holds only `Cut::Nothing` operations (a touch
  probe) stays out of the count. Cuts that the sim does not count (`Cut::NotCounted`,
  such as a plasma torch) keep their setup in it.
- With no cut in the plan, every setup with an active operation counts, as before #9085.

The three callers give `!planned.is_empty()`: `simulate_program`, `PlaySeed::gather`
and `field_view_with` (through `judged_target` and `display_target`).

### Why
When `Setup1` cuts and a differently aligned `Setup2` holds only a touch probe,
`carry::walk` enters only `Setup1`, and `simulate_program` calls `part_facets`. It
counted the setup of the probe, saw two setups that hold the part differently, and
refused. A gouge in `Setup1` was then only a "did not judge" note that holds no post.
The judged playback and the field view had the same refusal.

`Cut::NotCounted` stays in the count, so no "not judged" line is lost on the setup
sheet, the Checks card or the field view while a turned setup holds a cut that is not
simulated.

The block that a caller draws comes from its plan. The plan of the playback stops
before the first operation with no toolpath, so it can be empty while the document
has a cut. The playback then draws the block of the setup that it stops in, and the
part in the frame of a different setup is no match for it. Thus the plan of the
caller decides, and not the operations of the document.

### What was considered and dropped
- A change of `simulate_program` alone (`parts_facets_in(world, walked.frame.as_deref())`
  when `!walked.spanned`): the playback and the field view call `part_facets` too, and
  they would keep the fault.
- Always leaving out `Cut::Nothing`: two turned setups that only probe have an empty
  plan. The field view and the playback draw the block of one of them and still need
  the refusal.
- A flag that `part_facets` reads from the document ("some operation is
  `Cut::Counted`"): it is not true for the plan of the playback. A probe with no
  toolpath in `Setup1` before a cut in a turned `Setup2` gave the block of `Setup1`
  with the part of `Setup2`, and no note.

### Cost to change later
Local to `part_facets` and its three callers (`stock_sim.rs`, `stock_play.rs`,
`stock_view.rs`).
