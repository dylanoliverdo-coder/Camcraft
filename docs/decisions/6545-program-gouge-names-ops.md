## #6545 - The program gouge names its operations; a counterbore break-through is not a gouge

**Decided.** The issue guessed that a through drill into a bottom-side
counterbore reads as a false gouge. It does not. On the public plate
(`interface_plate_y.step`, MCP run, drill Ø5.5 on the 8 counterbored
holes, alone) the program gate is clean: the column model stores one top
per cell, so a bottom cavity cannot make a top-side gouge. The refusal in
the plate run comes from the M8 tapped holes: the model carries a thread
with a minor of Ø6.779, a Ø6.8 drill reads 5 cells at 16.00 mm there, and
the tap core is judged against the same wall. That is the thread case that
#6374 and #6242 work on, so this PR does not touch the gouge law.

What this PR changes: the program-level gouge clause now adds
` - reached by <ops>`. It lists, in program order, each op that has a feed or
plunge move within the tool radius of the worst cell with its tip at or
below that cell. It reads the plan that the sim walked. A program whose ops are not all in one setup
stays unnamed (its cached moves are not in
the frame of the cell). The clause blocks exactly as before.

**Why.** The Done-means of the issue: "a real gouge names its operation and
position". The position was there; the operation was not. Naming adds words
to a refusal that already blocks. It cannot loosen a gouge check.

**Dropped.**
- Widening or relaxing `wall_slack` or the tolerance for holes that break
  into a cavity: the plate run shows it is not needed, and it would loosen a
  safety floor check.
- Naming by re-running the sim per op: costs a full sim for each op on a
  path that already refuses.

**Cost to change.** One module (`posting_sim_named.rs`) and one line in
`posting_sim.rs`. Remove both to go back to the unnamed clause.
