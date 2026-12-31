## #9793 - The first move after a change of offset, origin or setup

**What was decided** (order of the coordinator,
https://github.com/NeoTech/Camcraft/pull/9798#issuecomment-8181737838):

- **One rule for the Siemens 810M post.** Before the first move after a
  change, the post writes or refuses each of D, X, Y and Z. It takes nothing
  from the section before.
- **D.** A retract writes `D0`. When no tool change follows, the post writes
  the D number of the tool in the spindle again before any motion
  (`sinumerik.cps` does the same, #4144). With no TOOL record in the program
  there is no number to write, and the section is refused.
- **The start.** A feed or an arc first goes to StartX, StartY and StartZ of
  its own section. When one of them is not stated, the section is refused by
  name. The engine fills these properties with the last end point, so the post
  notes which of them the section states.
- **The order.** After a new offset, origin or setup: the retract, then X/Y at
  that height, then Z. This holds with and without a TOOL record. The old X/Y
  can stand over the part or the vise of the setup before, and the new
  clearance height can be below them.
- **#1614 stays** for a plain tool change, a program stop and a trip home in
  the same offset and setup: Z to the clearance height, then X/Y.
- **One refusal for each section** in the 810M post and in the Centroid mill
  post, and no move of a refused section. In the Centroid post this includes a
  section whose preamble was refused.
- **A change inside an open section** (an offset or an origin that changes
  with no new section) is refused by name in the Centroid post
  (https://github.com/NeoTech/Camcraft/pull/9798#issuecomment-8194347331).
  Only a preamble retracts and writes the offset word, and this change has
  none. A retract in the middle of a section was dropped: the offset word
  would still be missing. The 810M post refused this change only when Z was
  not up. It now also refuses an offset that changes after the preamble with Z
  up: it cut in the old offset with no warning.
- **A setup name that has no printable character** does not drop the stop. The
  two posts write `UNNAMED SETUP`, as the other mill posts do.

**Why.** With `D0` active, `G0 Z26` brings the spindle nose to Z26, not the
tool tip. An unstated start sent the tool down at the old end point.

**What was considered and dropped.**

- To go across first after each tool change too: #1614 has a reason for its
  order (a control stops at its Z limit when a long tool can not clear), and
  the order of the coordinator keeps it.
- To refuse a first section that has no TOOL record: no retract comes before
  it, so no `D0` is active. It posts as before.

**Cost to change later.** Small: `frameChanged` and `xyFirst` in
`assets/posts/sinumerik-810m.cps`, and their pins in
`crates/post/tests/script_dialects/sinumerik_810m_first_move.rs`. Not run on a
real control.
