## #9950 - First traverse of a drill that a turning post writes

A turning post opens an on-centre Drill (no cross holes) with one diagonal rapid `G00 X0. Z<R>` from the place where the tool stands. `clearance_z` is not in the program. The first-traverse law read mill orders only, thus no law read this move.

### What was decided

1. The law is in its own module, `first_traverse_turning`. `generate` and the live read of the post (`first_traverse_live`) use the same two functions.
2. The height is the R plane of the first cycle record. It is not the end of the first move: with the clearance not over R, a path from before #9651 has no rapid to R, and its first move ends in the hole. A path from after #9651 opens with a rapid at R.
3. The law asks which post writes the section, not the kind of the work. It reads a Drill on a lathe, and an on-centre Drill on a mill-turn (`lathe_voice::voice`), because only a turning post can write that one. It does not read a Drill in a setup that holds the part in the spindle of a mill: that post goes to the clearance height first.
4. The height is judged against the fixtures only (`stock_top` is `-inf`).
5. `Warning::FirstTraverseLow` has a field `lathe` (`#[serde(default)]`, so old files load). The text names the R plane as the remedy. On the issues card it is a cause of its own, because a finding of the mill law has a different remedy. For the same reason it has its own line in the display fold (`warning_fold`).
6. A stamp salt (`first-traverse-lathe-drill-9950`) makes the cached axial drills of a lathe and a mill-turn read Stale one time.

### Why

- A fixed `stock_top` would refuse correct programs that face the raw bar and then drill (`setup_align_lathe`, `drill_prior`): the raw bar is taller than R before the facing.
- The field on the present finding keeps the check class, the live read, the refusal and the NC simulation the same as for a mill.

### Dropped

- To read the raw stock top: see "Why".
- A new `Warning` variant: it repeats the class, the merge and the refusal of `FirstTraverseLow`.
- To read the end of the first move: wrong height with the clearance at R (point 2).
- To read the clearance height in a part-in-spindle setup: a new law for a different post. This PR adds none.

### Limits

- The stock that the diagonal crosses is not read, for example the wall of a cup when R is under its rim. This has an issue of its own.
- On a mill-turn the mill law also reads an on-centre Drill at its clearance height, as before. With the clearance at R, a fixture over R gives the two findings, each with its remedy.

### Cost to change later

Small: one module, one field and one salt. A law that reads the stock along the diagonal can go into the same module.
