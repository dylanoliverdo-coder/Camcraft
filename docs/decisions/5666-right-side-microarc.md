## #5666 - A shipped machine file for a microARC 4 on the right side of the table

**What was decided.** Ship `assets/machines/tormach-770mx-microarc4-right.mch`
("Tormach 770MX + microARC 4 (right side)"). It is the left-side file with
`"axis": [-1.0, 0.0, 0.0]` on the `arc4` part, and a new name and
description. The guide section "A rotary on the right side of the table"
names it and states what the post gives for the indexed walkthrough part on
the right side. `crates/app/tests/first_4axis_part_right_side.rs` pins that
statement.

**Why.** The issue allows a second machine file ("or ship a second machine
file for it"). The guide told the reader to copy and edit a machine file by
hand. A hand edit of a safety value (the A sense) is easy to get wrong. A
right-side unit is the left-side unit turned 180 degrees about Z, so a + A
turns the part the other way about machine +X. That is the second sign of
`axis` in `assets/machines/AGENTS.md`. The whole right-side setup is the
left-side setup turned 180 degrees about Z. Thus the expected program is the
left-side program with the sign of each X, Y, I and J word changed, with the
same A and Z words. The test builds both jobs through the app's own commands
and compares the two programs line by line. One A word differs from that
expectation: the face under the bar posts `G0 A-180` on the right side where
the left side posts `G0 A180`. The position is the same, but from A90 the
rotary turns 270 degrees the other way with Z retracted. The test and the
guide state the real output. A change of the post's choice between A180 and
A-180 is post logic, outside this issue.

**Dropped.**
- Keep "copy the file and edit it" only: a hand edit of the A sense, and no
  test of the right-side program.
- A new example project and program (`examples/...-right.camproj`): the
  page tests and the example catalog would need a second copy of each
  check. The test builds the right-side job, so the pin needs no new
  example file.
- A post option that reverses A: the machine file already states the
  direction sense, and a second switch makes a double reversal more likely.

**Not decided here.** Issue items 3 and 4 (a PathPilot setting that also
reverses A, and a PathPilot simulator reading of a right-side program) need
a run in the PathPilot simulator. The issue stays open for them.

**Cost to change later.** Low: one machine file, one library entry, two
inventory rows and one guide paragraph.
