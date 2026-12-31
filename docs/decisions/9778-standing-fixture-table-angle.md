## #9778 - A fixture that stands still is judged at the posted table angle

**What was decided.** On a machine where one rotary of the A/B pair turns
the table and the other tilts the head, the post gate carries the path into
the frame of the machine and reads the steel that stands still there. The
angles come from the joint solver that the post and the travel check use
(`machine::tilt_chain::path_joints`), so the gate judges the angles that the
post writes. The line of the table goes through the rotary pivot of the
setup, as in the index-swing clause. Steel that turns with the part keeps
its reading in the frame of the part. A turn of the table inside one move is
cut into chords, and the steel grows by the largest distance between the
true tip and its chord.

An upright move between two leans counts too. The post sends it through the
same solver, and a table that turns without end then holds the nearest whole
turn (`JointTrack::step_upright`). The travel check and the time estimate do
not step it, as before: such a table has no travel to check.

A pose that cannot be read is refused by name ("a fixture that stands still
is not judged: ..."): a C turn on the same path, a table line that is not
along +X or +Y, a stated pivot or offset that moves the line, joints that
the solver refuses, and joints that do not hold the tool axis of the move.
A pair with one rotary that states what it turns and one that does not is
refused too, on each path that leans: the post still writes a pose of one
letter there (A0 B180), and the gate cannot know if that turns the table.

**Why.** The letters of a tool that points below the horizontal are B180 and
an A. Under an A head, B180 is a turn of the table. The gate read the clamp
as if the table did not turn, and a holder 5 mm inside the clamp posted with
no finding.

**Considered and dropped.**

- A refusal of each such operation by name. It is enough for the safety
  rule, but the derived machine table is also steel that stands still, so
  each program that turns the table would be refused, clear or not.
- A new frame in the sweep of `verify::workholding`. Its sweeps stand the
  tool upright, and this head leans. A path in the frame of the machine lets
  the laws that exist do the work.

**One verdict of #8085 changes.** For an A table under a B head, a pose that
crosses the B seam was read in the frame of the part and gave a hit on the
machine table. The joints say more. At A 12 the post writes 0.1 deg of A. At
the bottom pole it writes a full A turn with B at 0: the tool stands upright,
and its tip goes down to 15 mm under the line, 5 mm over the table of that
test. The two are now clear. The test
`the_post_gate_walks_the_seam_by_the_mounted_machine` reads the joints, and
pins that the full turn strikes a table 14 mm under the line.

**Limits that stay.** The warnings at generation and the link planner still
read the frame of the part on such a machine; the live post gate decides. A
job that is clear on the machine can stay held by such a warning, which is
the safe side.
The clearance report says "not checked" when the table turns under a tilting
head. A pair where no rotary states what it turns (a job saved before #804)
keeps the decision of #9702.

**Cost to change later.** Low: `fixture_table_head` (app) selects the
machines, `verify::table_turn` (sim) makes the path.
