## #9929 - A fixture that rides the part is judged on the other way round too

**What was decided.** #9841 judges a fixture that stands still on each way
that the control can turn a rotary table under a tilting head. A fixture that
rides the part is now judged on the same other ways. The rule that says when
a table has two ways is that of #9841 and did not change: `rollover: true`, or
`rollover` not stated and no shorter travel, and a turn of 180 deg or more.

**Why.** On the other way the tool goes round the part on the other side. From
A120 to A-120 the posted turn goes through A0, and the other one through A180.
A jaw at A180 was read as clear, with no message.

**How.** The part and the jaw stand still, and the tool goes round them. The
turn is cut into short pieces, and each piece holds the one tool axis of its
middle. The jaw grows by the most that the tool stands off that axis: at most
0.25 mm at the far end of the tool, and more only past 4096 pieces of one
chord. The posed law of a path has the same step.

**Only findings are added.** The posted way is read as before. With
`rollover: false` nothing changes. The other ways are read one time, and not
also for the path with the posted B (#9840): the angles of the table are the
same for the two.

**A table that cannot be read is refused by name.** When the table can wrap and
its line, or that of the head, is not exactly along X or Y, the gate cannot
know the turn. The text names the table and `rollover`. Before, such a job with
only a riding fixture had no message. `rollover: false` ends this hold. It does
not end a hold of another law: a line such as `[0, 0.7, 0.7]` is also refused by
the index swing law. The lines are read only when a turn has another way, so a
job that holds one tilt gets no new hold for a line that stands a little off.

**With #9846 and #9954 (merge of `main`).** The posted way is now read on the
joints that the post writes, and also by the letters of the path. This change
adds the other ways to it. A jaw at A45 in a turn from A120 to A-120 is found
on the posted way. A B table with `rollover: false` and no travel goes on from
B120 to B240, through B180: a jaw there is a strike of the posted way. Two tests
of this change expected a clear verdict for it, and were corrected. With a
travel of -360 to 360 the post writes B-120, the table goes back through B0,
and the jaw at B180 is clear.

**Considered and dropped.**

- A path with an axis at the end of each short piece, for the fixture laws to
  turn between them. Those laws turn the A and B letters. At B 180 the letters
  jump to B -180, and the law then sweeps a full turn that no machine makes.
- To judge the posted way with the same pieces. It would change the verdict
  with `rollover: false`. See the limit below.

**Limits that stay.**

- #9934 (an A table under a B head, the posted way between two leans) stays open.
  Of its places, only a jaw at A45 was tried with the reading by the joints.
- A feed on the other way is read wider than the tool. The law of a leaning feed
  puts the tool in a vertical column, and here each piece gets one. A jaw
  beside the tool can be held with some mm of air. It never passes one that is
  struck. The steel that stands still is read the same way.
- A machine that states for one rotary only whether it turns the part gets no
  reading of its other way for a riding fixture.
- The laws of the part itself (gouge, contact) are not read on the other way.

**Cost to change later.** Low: `verify::part_turns` (sim) makes the pieces, and
`riding_hits` in `fixture_table_head` (app) reads them.
