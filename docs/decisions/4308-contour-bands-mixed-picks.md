## #4308 - Closed rings and open runs in one pick list take the finish bands together

**What was decided.** A 2D Contour pick list that holds closed rings and
open runs together now takes the finish sequence (until now it was refused
by name). Each radial band cuts the rings of the band first, then every
open run of the band at the same allowance and feed, before the next band
starts. The rings are planned exactly as `contour_finish_bands` plans them
(all bands first, so the cross-band lead fence of #4303 stays). Rings and
runs of one band are joined at the clearance plane, as two bands are. A
band whose runs cannot be cut, or cut nothing, refuses the operation by
band. The floor allowance stays at the operation's stock to leave.

**Why.** The issue asks for the full offset sequence on every Contour
source, all items at one radial offset before the next, and no keep-down
link across radial bands. Ring first, then runs, is the order of the plain
(unbanded) mixed path, so a user sees the same item order with or without
the sequence.

**Dropped.** (1) Cutting each band of the rings with the plain single-band
ring contour inside a `contour_finish_each` closure: simpler, but it loses
the cross-band lead fence of #4303, so a lead of one band could cross the
wall cut of another. (2) Joining rings and runs inside a band with the
app's `stitch` link: it can keep the tool down between a ring and a run; a
clearance rise is the safe and simple join here.

**Still open on #4308.** The DXF sketch source keeps its refusal of the
finish sequence. The explicit open boundary keeps its one-chain
restriction, as the issue says.

**Cost to change later.** Small: the join and the order live in
`contour_finish_rings_runs` (motion) and one branch of the Contour arm in
`generate.rs`.
