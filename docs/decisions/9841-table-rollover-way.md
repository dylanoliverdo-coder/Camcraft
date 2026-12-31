## #9841 - A table that can wrap is judged on both ways round

**What was decided.** On a machine with a rotary table under a tilting head,
a fixture that stands still is judged on each way that the control can turn
the table. This applies when the table states `rollover: true` or does not
state it, and a move turns it 180 deg or more between two poses. The gate
reads the posted turn and the turn the other way to the same pose. The post
is refused when the fixture is struck on one of them. A way that cannot be
read is refused by name, and the text names `rollover`.

**A stated `rollover` decides**, whatever the travel says. `true` is judged on
both ways. `false` keeps the one way of the posted angles. This rule is the
coordinator's, on the PR.

**Why.** From B120 to B-120 a control that wraps the axis can go 120 deg
through B180. The gate read 240 deg through B0, so a clamp at the B180 place
was read as clear. A machine file does not say which way its control takes.
The rule is the coordinator's, on the issue.

**When `rollover` is not stated, a travel shorter than a turn has one way.**
The two ways together cover the full circle. The posted way is inside the
travel, so the other way must leave it. The gate then judges the posted way
only. "Shorter" is more than one step of the control, 0.01 deg: a control that
wraps an axis can show it from 0 to 359.999, and that is a whole turn.

**The refusal names the other way.** When only the other way is struck, the
text of the post names the table and says to state `rollover: false` if the
control always turns the posted way. The posted program does not go there, so
the user could not find the strike without it. For a table with no stated
travel the text asks for the travel too: `rollover: false` alone makes such a
table turn without end, and its posted angles change.

**With #9840.** The gate reads the path with the stated B and with the B that
the post writes at a pose along Y. Each of the two is read on each way round
of the table. A move is called "the other way only" when the steel that rides
the part is clear on both readings and the steel that stands still is clear on
the posted way of the first reading that strikes. The joints of the first
reading are those of the post.

**With #9863.** The turns of a lone A table about X are one more reading of the
same loop, and each piece reports its own move. No machine has the two laws:
#9863 needs one rotary, and the other way round needs a table and a head. So a
strike on such a piece is always a strike of the posted way.

**A turn under 180 deg has one way.** The posted turn is then the short way.
A control that goes the long way round for a small turn could not run a
tilted cut. At 180 deg exactly there is no short way, so both are judged.

**Considered and dropped.**

- A refusal of each such move by name. It is safe, but it refuses each job
  that turns the table by a half turn or more, clear or not.
- One way for `rollover: true` with a travel under 360 deg. Such a file
  contradicts itself, and the job posted through a clamp with a travel of
  0 to 359.999. `rollover: false` ends the hold.
- Only the short way when `rollover: true`. A control parameter can still
  select the way by the sign of the angle.

**Limits that stay.** The list of fixture findings (`get_fixture_findings`)
does not say which way struck; the refusal of the post does. When one move
strikes one clamp on the posted way and a second clamp on the other way, the
text names the two and does not say that the second is on the other way. The
head rotary is read on its posted way only. The way
of the table between two operations is not part of this reading.

**Cost to change later.** Low: `verify::other_ways` (sim) makes the ways, and
`way_unknown` in `fixture_table_head` (app) says when they count.
