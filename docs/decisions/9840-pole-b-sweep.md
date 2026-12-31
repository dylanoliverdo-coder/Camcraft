## #9840 - A swing to A 90 is read at the B that the post writes

**What was decided.** At A 90 and A -90 each B gives the same tool axis. A
path holds an axis and no angles, so the B that the sweep reads there comes
from rounding (or from the B that the operation stated). The post gate now
asks the joint solver of the post (`machine::tilt_chain::JointTrack`) which B
it writes at each such pose. Where that is a different B, the fixture laws
read the path a second time with the posted B. A strike on either reading
counts.

- A table that turns without end keeps the B that it held.
- A chain with A outside (an A table under a B head) goes to B 0, if the
  travel of A has A 90. If it has only A -90, it goes to A -90 B 180. #9846
  reads the joints, so the tool is read on its own side there too.
- A machine with two rotaries whose B has a travel writes the letters as they
  come. The path is read one time there, as before.
- A machine whose one rotary is an A table has no B. #9863 reads its turns as
  an angle about X.

B 180 and B -180 are one pose but two letters, and the sweep turns between
them through B 0. The second reading takes the letter that the table holds,
at the pole and at a lean before or after it. A half turn out of the pole is
thus read on the side that the table takes.

The pole is an A within 0.0005 degrees of 90, the limit of the solver.

**Why.** From the upright to A 90 with a stated B of 50, the sweep turned B
from 0 to 50 on the way. The machine holds B at 0. The holder goes 1.8 mm
into a fixture on that way, and the gate said nothing.

**Why the stated reading stays.** The order for this issue is: where the pole
leaves the way open, judge both ways, never the easier one. The second
reading only adds findings, so no verdict gets looser. The cost is that a job
can stay held for a swing at the stated B that the machine does not run. It
was held for that before this change too, with one exception. Where the steel
stands still and the table makes a half turn, the second reading solves the
joints again from the changed letters and goes the other way round. That can
hold a clear job. It refuses, it does not post.

**With #9833.** `fixture_lone_table::judged` acts on a machine with one rotary
only. The gate asks it first, on the stated path, and then reads the hits of
the two ways. A lone A table has the two laws at one time: see #9863.

**Considered and dropped.**

- A limit for small numbers in `cl::axis_to_angles`, so that B reads 0 at the
  pole. The post uses the same function, so it changes posted programs. It is
  also wrong for a table that holds a B other than 0, and for a machine that
  writes the stated B.
- The two ways in `sim::verify::midpose`. The sim crate does not know the
  machine.
- Each B angle compared by whole turns. It takes B 180 and B -180 for one
  letter, and the sweep does not: a strike at the seam was missed.

**Limits that stay.** Each of them can miss a strike. `main` has them too.

- The warnings at generation and the link planner still sweep the stated B.
  The live post gate decides on the fixtures, and on the part (#9846).
- The limits of the first form (A -90 B 180, a half turn with no pole, a table
  that stands at B 180, a lean with an A and a B on a chain with A outside) are
  gone: #9846 and #9954 read the joints.

**Cost to change later.** Low: two modules in the app crate,
`fixture_pole_b` and `pole_swing`.
