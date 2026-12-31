## #9846, #9954 - The post gate reads the part on the turn that the machine makes

**What was decided.** At A 90 and A -90 each B gives the same tool axis, so a
path cannot say which B the machine holds there. The joint solver of the post
can. A new app module, `pole_swing`, gives each swing to or from such a pose
as the machine turns its joints, in the pieces of #9863 (`swing_pieces`). It
gives only the swings whose way differs from the way that the path states.

- A table that turns without end keeps the B that it held.
- A chain with A outside (an A table under a B head) goes to A 90 B 0. Where
  the travel of A has no A 90, it goes to A -90 B 180. The two hold the same
  tool, but the tool turns there on a different side of the part.
- The same chain keeps the A that it held where the tool lies along X (B 90 and
  B -90). The travel of A can also turn a lean to its other solution: A 45 B 0
  is A -135 B 180.
- The same chain turns its joints evenly from one lean to the next. The letters
  of a lean with an A and a B do not turn evenly then, so the two ways part
  between the ends (#9954).
- B 180 and B -180 are one pose. A table that turns without end takes the near
  one, so a turn across B 180 or a half turn is given too, with a pole in the
  path or without one.
- A lone A table turns about X alone (#9863).
- A machine with two rotaries whose B has a travel writes the letters as they
  come. It has no second way, and its verdicts stay as they were.

**The post decides which joints.** The Fanuc and the Doosan post write the joints
of the solver. The Haas and the Tormach post write A alone, also on a machine
that has a B: A takes the short way about X and counts on through 180, and the
post refuses a pose off the YZ plane by name. So the gate asks the script that
writes the program (`post::dialect::solves_joints`: the text of the script calls
the solver), and reads the joints or A alone. A script that the user gives at the
post is read as itself, not as the mounted post. A script that cannot be loaded
gets the reading by the joints, and the post refuses it.

**A cut with no continuous branch is still read.** The post refuses such a cut
by name. The gate reads the turn too, because the refusal says nothing about what
is on the way: the user gets the two findings at one time. The cost is a second
finding on a program that is held already. Dropped: to skip such a move, which
makes the gate say less.

The post gate reads these swings against each part, for a feed and a rapid,
and a rapid against the raw stock too. The 'Do not touch' law and the fixture
laws (#9840) read the same swings. A finding holds the program. The clearance
report measures the stated way only, so it adds "not computed" to an operation
with such a swing, and does not pass it. Its distances are those of the stated
way, and a strike on that way is still a collision in the report.

**Steel that stands still.** Under a turning table with a tilting head, this
steel is read on the path in the frame of the machine, at the joints of the
solver. On a move where the table stands at zero, that path had the axis as
the letters of the path say it. Along Y these letters can say a B that the
table is not at, so a clamp on the way to A 90 was not found when the table
turned in a different move. `sim::verify::machine_path` now gives each such
move the axis of the head. A post that writes A alone never turns a B table,
so there this steel is read on the way of A too, in the frame of the part.
Dropped: a second machine path for the pieces of each turn, with a solver that
starts at each piece. It does not know the B that the table held, and it does
not repair the cause.

**The raw stock when it is the source.** An operation on the stock has no
separate stock to judge: its source is the stock. The law reads that one
(`stock_top_law::kerf_stock`), as generation does.

**The pieces.** A law turns the letters from one end of a piece to the other,
so the letters have to stay on the way inside each piece. No piece goes over a
pole or over B 180. Beside a pole, where a small turn of the joints is a large
turn of B, a piece is halved until the letters are 0.005 degrees from the way
or less.

**Why in the post gate and not at generation.** The machine is not in the
stamp of a toolpath: a user can change the machine, or the travel of an axis,
and no operation generates again. A verdict in the cache would then be of the
old machine. The gate reads the machine, the parts and the path as they stand.

**Why only what the stated way does not enter.** Generation reads the stated
way, with the allowances of each kind of operation (an engraved mark, a
chamfer, an undersize wall). The gate does not know them all. If the stated
way enters the part on a move, that is the finding of generation, or an
allowed cut. The gate adds a move that only the way of the machine enters.
The shank and the holder are judged apart from the edge, so an allowed cut of
the edge does not hide them. For the raw stock the stated way is not compared:
an operation ahead can have cut the stated way free, and then a strike on it is
no finding of generation.

**The kind of the finding.** `stock_sim`, the kind of a tool that enters the
stock or the part. No new kind.

**Considered and dropped.**

- A list of the kinds of turns to read (the pole, B 180, one letter), the form
  before #9954. It left out the lean with two letters. Now one comparison
  decides: a turn is read when the joints leave the stated way by more than
  0.001 degrees. On a chain with A outside that is most moves of a cut with both
  letters.
- A machine argument for `sim::verify::midpose`. The sim crate does not know
  the machine, and each law of each kind of operation would need it.
- The stated way with only its B replaced (the first form of #9840). It is
  correct for a held B and for B 0. It is wrong for A -90 B 180: the letters
  A 90 B 0 give the right tool at the end and the wrong side on the way.
- A second reading of the whole path. It reports the moves that generation
  allows, and it costs the time of a full check at each post.

**Limits that stay.**

- The warnings at generation and the link planner still read the stated way.
  The gate decides.
- If the stated way of a move enters the part inside an allowance, and the way
  of the machine enters it deeper with the same part of the tool, the gate
  says nothing of that move.
- A rapid is read against the raw stock as it was before the first operation.
  Metal that an operation ahead cut away still counts, so a correct job can
  be held. The message tells the user to move the tool away before the turn.
- Steel that stands still under a turning table with a tilting head is read at the
  joints of the solver, also for a post that writes A alone. For a B table under
  an A head the way of A is read too. For an A table under a B head it is not: a
  turn that such a post counts on through 180 is read the long way round only,
  unless the table can wrap. The other way round
  of the table (#9841) is read for the fixtures only, not for the parts.
- A script of the user that does not call the solver is read as one that writes A
  alone, and the stated way is read as always. If it writes other letters, that
  way is not read.
- A machine with an A and a B whose nest is not stated is read as the letters
  come, as the post writes them.
- Copies of a pattern after the first one are not read for this.
- On a chain with A outside the clearance report passes almost no operation that
  leans in A and B: it gives the distances of the stated way only.

**Which jobs are held now.** On a chain with A outside, a move between two
leans whose real way enters a part, the raw stock (a rapid), a 'Do not touch'
face or a fixture, where the stated way is clear. These are strikes. In a
measurement a ball finished a flat top with its lean turning in A and B by 0.5
to 20 degrees for each move, 2320 moves in all, a feed and a rapid. The new
reading held none. On 356 of them the stated way enters the part too, so the
gate leaves these to generation, and they say nothing about the new reading.

**Cost.** In a debug build the turns of 50,000 moves are found in 0.3 seconds.
The check of a part takes 0.4 to 0.8 ms for each move that turns 2 degrees on
its own way, and 4 to 6 ms for one that turns 20 degrees.
On the saved catalog job `multiaxis/five-axis` (3542 moves, 1004 of them turn on
their own way, no finding) the check of the part takes 2.2 seconds of the 2.9
seconds of the whole gate in a release build, and 5.4 of 6.2 seconds in a debug
build. The time is in the solid law, which reads about 16,000 pieces two times. It
stays as it is here: a faster reading of that law is a change of its own.

**Cost to change later.** Low: `pole_swing` and `operation::part_pole_b` in the
app crate, and one line in the post gate.
