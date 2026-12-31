## #9909 - The stock simulation sweeps a paired tap drill at its true radius

**Decided.** The simulation no longer makes a paired tap drill smaller. It
sweeps the drill at its true radius. The thread's minor band (#6125) is a
credit of the verdict (`credit_tap_bores`). The credit applies only on the
axis of the hole, only between the drill's reach and the drill, and only where
the part draws the wall at the thread's D1 (for a declared insert: at the
insert's nominal diameter or at the D1 of its thread). The reach is the radius
of the drill less the allowance of the thread. The generation verdict and the
re-judge of a kept path withhold their allowance too, when the part draws a
different wall that the drill cuts.

**Why.** The smaller sweep left stock that the drill removes. It also hid a
drill that is wider than a pilot hole drawn at its real size. The two faults
have one cause: the sweep, and not the verdict, had the allowance. The
simulation and the generation verdict must agree, or a program that one of
them refuses can post through the other.

The credit of the drill comes before the credit of a declared insert bore. A
credit answers only a column that still has the verdict of the model, and the
drill goes deeper than the thread. In the other order, the verdict convicts the
drill below the floor of the thread.

**Decided after the reviews.**
- **Two readings.** A credit answers for a column, and not for the operation
  that cut it. So it could also excuse a cut of the tap or of the thread mill
  in the ring, which `main` refuses. When the first reading is clean, the
  program is judged again with each paired drill at its reach and without the
  credit. The post is free only when the two readings are clean. Thus no
  program that the smaller sweep of #6125 refuses becomes free. Cost: the
  verdict of a clean program with a paired tap drill takes about two times as
  long. Other programs have one reading, as before.
- **Each hole alone.** A hole has the walls of its own threads and the lowest
  tip of the drill on its own axis. The thread of one hole does not excuse the
  cut in a different hole.
- **The limit of a wall is half of the step to the pilot hole.** A wall is D1
  when it stands nearer to D1 than to the table's pilot hole, and never more
  than 0.02 mm off on the radius. For M1.6 to M3 the step is less than 0.02 mm,
  and the fixed limit read the pilot hole as D1.
- **The floor of the credit is what stands directly under the foot of the
  wall.** Where the wall is open below (a flange over a cavity, a relief under
  the thread), the credit goes down to the tip of the drill, but not lower than
  the next surface. Where the part goes on under the foot, the credit ends
  there.
- **The mouth.** A chamfer, a steep lead-in or a fillet in the ring can rise
  one pitch above the wall. More than that has no credit. The straight wall of
  a shoulder beside the mouth is no part of the hole: when its nearest distance
  to the axis is less than the radius of the drill, there is no credit.
- **D1 comes from the thread, and not from the drawn hole.** A tap states its
  size. A thread mill's hole in the band of a table size is read as that size.
  A declared insert states its size too: its D1 is the nominal diameter plus
  0.2165 pitch. Before, the declared hole of an insert was its D1, and a pilot
  hole hid a wider drill.
- **The band is never wider than in #6125.** Its top is TD1 above the smaller
  of D1 and the declared hole. A thread mill's hole that is drawn a little
  under D1 (4.91 for M6 x 1) keeps its own top.
- **Each value that the verdict reads from the pair is in the stamp:** the
  allowance, the axis and the walls of each hole, and the copies. Two threads
  can have the same TD1 and different walls (M8 x 1 and 5/16-24). Without the
  walls, a change of the tap left the drill `Ok` with the verdict of the other
  thread.
- **Pattern folders.** The program verdict does not cut the copies of a
  folder. Thus the generation verdict of the drill reads the hole at each
  copy, and the copies are an input of its stamp.
- **A saved paired drill is asked again.** The stamp of a paired drill has a
  salt. Each saved paired drill reads Stale one time and must be generated
  again. Without the salt, a program that the simulation cannot judge would
  post on a verdict of the old rule.

**This replaces two parts of #6125.**
- "The simulation sweeps the drill at d/2 - TD1/2" is replaced by the credit.
- A thread mill has no nominal size of its own: its hole gives the minor
  diameter. A hole inside the 6H band of a table size (ISO metric, UN) is now
  read as that size, thus its wall must be at D1, and the top of the band is
  the top of that size. A hole in no table band is its own D1, as before.

**Costs.**
- A hole drawn between D1 and the drill (for example 6.7 or 6.75 for a 6.8
  drill) is now refused. The drill does cut that drawn wall. For an M3 x 0.5
  insert this is a hole drawn at 3.13 with a 3.15 drill (D1 is 3.108).
- A hole drawn under D1 by more than the limit of a wall is now refused too:
  M8 at 6.56 or 6.60 with a 6.8 drill, or a D1 that is rounded to 0.05 mm for
  M1.6, M2 and M2.5 x 0.35. `main` posts these. The remedy for this cost and
  for the one before: draw the hole at D1 or at the size of the drill. Near
  the limit the lattice decides: 6.62 posts on one lattice and is refused on a
  different one.
- A declared insert whose hole is recorded above its D1 has a lower top of the
  band: 3.248 and not 3.270 for M3 x 0.5 with a hole of 3.13.
- A hole drawn at the size of the drill with few sides can be refused. The
  chords stand inside the circle, and the drill cuts them: 0.065 mm for a 6.8
  hole with 16 sides, 0.029 mm with 24, 0.016 mm with 32. From 48 sides it is
  0.007 mm, less than the tolerance of the verdict (0.01 mm), and the job
  posts. The remedy is a finer import of the part.
- A thread mill of a custom size inside a table band is read as the table
  size.
- The sub-cell wall check (`refine_walls`) does not read paired tap drills,
  as it does not read twist drills.
- The stock key hashes the radius. In an old project, an operation after a
  paired drill can read Stale one time.

**Limit that stays.** The program verdict reads columns of about 0.4 mm. A cut
of a few hundredths past a wall can fall between them: a 6.85 drill in a 6.8
hole (0.025 mm on the radius) is refused on one lattice and not seen on a
different one. This is so for each drill, paired or not, and `main` has it
too. From 0.035 mm the cases that we tried were refused. A shoulder beside the
mouth that leans more than about 3 degrees, and is not higher than one pitch,
still has the credit: it cannot be told from a lead-in or a fillet by its lean.
`main` posts that job too.

**Dropped.**
- To keep the smaller sweep and add the missing stock removal by hand: two
  models of one cut, and the hidden gouge stays.
- To credit each wall inside the band: this hides the 6.9 drill in the 6.8
  hole, which is the defect of the issue.
- To ask for a vote to free the one job that `main` holds: the second reading
  keeps it held, thus no vote is necessary.

**Cost to change.** Low: one credit in the sim crate, one pairing file and one
reading in the app crate. No file format changes.
