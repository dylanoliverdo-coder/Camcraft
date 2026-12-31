## #8954 - Thread stock laws read the unturned grid

**What was decided.** When the WCS is turned about Z, the thread's stock
laws (the R plane, a drilled hole, a cleared boss) run in Setup S. The
path is mapped back by the same turn that puts the toolpath back. The
hole centres are the saved setup copy, not a second turn of the
generation centres. The grid is the one the program ahead cut, not its
turned copy.

**Why.** Generation turns the path and the holes exactly.
`rotated_z_conservative` gives each cell the highest source top in its
box, plus one cell, so a wall grows by more than the one cell those laws
allow. A hole that was drilled, and a boss that was cleared, then read as
solid at the stock top. A larger slack would hide real stock. An undrilled
hole and an uncleared boss are still refused. Tap and Bore still read the
turned grid. They were not measured.

**Dropped.**

- A larger permitted distance in the judge.
- A change to `rotated_z_conservative`. Tap and Bore share that copy.

**Cost to change later.** The laws move back onto the turned grid in the
one branch of the Thread arm. `left_setup` can go when nothing else reads
the unturned grid.
