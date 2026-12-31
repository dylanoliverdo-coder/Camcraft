## #9863 - A turn of a lone A table is read as an angle about X

**What was decided.** On a machine whose only rotary is an A table about X,
the fixture laws of the post gate read each turn in the YZ plane a second
time: as an angle about X, the short way round. That is the turn that the
LinuxCNC and Tormach posts write. A strike on either reading counts.

- The turn is cut in pieces of one degree at most, and at each pole
  (`swing_pieces`). A piece that starts or ends at a pole has the letters of
  its own side there (B 0 or B 180). So in each piece the letters and the
  angle hold the same axis, and the laws and the sweep in `sim` do not change.
- A turn whose letters leave the YZ plane is always read this way, also a very
  small one. A piece over the pole had such letters, and the law about the line
  of the table reads nothing there: a clamp that stands still was missed on a
  long travel from A 90 to A 90.5 (review 6548736068).
- Which machine posts this way is the answer that the seam law has already
  (`tilt_chain::posts_a_turn_short`, #8085).
- A turn of 180 degrees can post on either side by the last digit. The two
  sides are read.

**Why.** A path states an axis, and the sweep turns the A and B letters of it.
At A 90 each B is the same axis, and past A 90 the letters say B 180. This
machine has no B. From the upright to A 90 with a stated B of 90, the sweep
turned the tool round by the side, and the machine turns it straight down. A
jaw on the real way was missed for 26 of 37 values of B.

**Why the reading by the letters stays.** The reading about X only adds
findings, so no verdict gets looser. Other posts can write the letters on such
a machine. The cost is that a job can stay held for a way that this machine
does not turn. It was held for that before this change too.

The pieces have a cost of their own. The laws read a pose at the end of a move
with a wide upright column round the tool, and now each piece ends on a pose.
So a fixture that is read as a box alone can be held with a true gap (27 mm in
the worst box of the review, 5088103578). A fixture with a mesh is almost not
affected. It is a refusal by name, not a missed strike.

**With #9833** (steel that stands still beside a lone table). The pieces are
read about the line of the table too, so a clamp that stands still is judged
on the real way. Before that, `fixture_lone_table::judged` reads the stated
path.

A clear clamp can be held. For a rotary kind the reading by the letters stays
too, and over a pole it reads the clamp in the frame of the part, where it is
in a different place. Review 6549164907 measured this on `1c3a39f733`, before
the cut at the poles: 532 of 2852 clear moves were held, with a true gap of up
to 52 mm, and 865 clear 3+2 jobs were refused by name. The cut at the poles
does not take these holds away.

**Considered and dropped.**

- `B 0` at the pole in place of the stated B. It is correct for a turn into
  the pole. It is wrong for a turn out of it to the far side (A 160).
- The flag `a_turn_short` for steel that rides the part. It only changes the
  side of the B seam. The letters still go through B at the pole.

- The turn as an angle about X in `sweep_on` of `sim` (review 6549164907), in
  place of the cut at the poles. It took the held clear moves to 57 of 2852 and
  the 3+2 refusals to 0, with no missed strike. But it lets jobs post that are
  refused now, and it did not have a gate, the heavy steps or a turn of exactly
  180 degrees. It can come later as its own change. The cut at the poles is
  sufficient for the two reviews: the jobs that posted through a clamp in
  6548736068 and in 6549164907 are tests, and each one is refused now.

**Limits that stay.**

- The warnings at generation and the link planner still sweep the letters. The
  post gate reads the part on the way of the table too (#9846).
- A lone A that turns the tool (a head) is read by the letters only.
- `judged` reads the letters. Where they leave the plane of the table on the
  way (A 90 with a stated B of 90), a 3+2 job with steel that stands still is
  refused by name, clear or not, and the table can make that turn. It refuses,
  it does not post. The derived machine table is such steel.

**Cost to change later.** Low: one module in the app crate and one call in
`fixture_pole_b`.
