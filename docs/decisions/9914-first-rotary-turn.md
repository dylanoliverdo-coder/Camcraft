## #9914 - The first turn of a rotary operation is read at the post

**Decided.** The post gate reads the first rapid of each of the five rotary
kinds, on the machine and the post that are mounted now. Where the tool goes
through the part or the stock on that rapid, the post is held. The finding
has the kind `rotary_turn`, as the finding of #9876.

- The start is the one that the post writes: the target X/Y, Z at the
  clearance or at the target Z where that is higher, and A0 B0. Each section
  starts at A0 B0, because the Fanuc and Doosan DNM posts write the rotaries
  to zero before a section that follows a tilted one.
- The turn goes in the joint angles that the post writes (`JointTrack`), not
  in the letters of the pose. The clause reads each nest of A and B, also the
  one with B outside A.
- Two ways are read: all axes in proportion, and each axis at its own rapid
  rate. One way that strikes holds the post.
- An axis with a rate that the machine does not state can be at any place
  while the others move. Two stated axes keep their rates, and the third is
  read at each place. With one stated rate, or none, each place of each axis is
  read: one rate alone gives no order. The orders of one axis after the other
  (the ends) are read on their lines. The places between them are read in
  parts that are halved until no point of the tool is more than 1 mm from a
  place that was read. A turn that needs more than 65536 places is refused.
- A strike that is less than 1 mm deep and only between those lines can pass.
- Thus a rate that is taken out of the machine file does not turn a hold into a
  program. The price: a turn that is clear at the true rates can be held while
  they are not stated. The finding then names the missing rates, and says to
  state them.
- The finding names a clearance height that is clear. If there is none, it
  names a first pose that is clear and that the rotaries can hold. The search
  reads each answer with the same law. No kind has a setting for its first
  pose, so the text gives a step that exists: Climb or the order of the two
  edges in Rotary Flow, a second setup in the others.
- The numbers are the words of the program (from the work zero). Where the
  program has a different number for the height, the text gives it from the
  zero of the model too, because a fixed height is typed from there. A work
  zero that is turned gives the numbers of the model, and the text says so.
- The post of the document is read also where a different script is given at
  the post, as for #9876. The finding names the selected post, and says to
  select the post that writes the program.
- A script that declares `rotariesBeforeTraverse` (Haas, Tormach) is not read:
  it turns at the safe Z. Each other shipped post without the joint solver
  turns A alone first, or refuses a tilted move. A user's own script that
  declares nothing is read the strict way.

**Why at the post.** Generate does not know the post, nor a machine that is
mounted later. No stamp moves and no saved job gets stale.

**Considered and dropped.**

- A start pose of A0 B0 in `rotary_hits`: it starts at the first point of the
  path, and the post does not go there with the tool upright.
- A turn at the clearance height, written by the post: the holder then stands
  in the bar (row of 2026-12-29 on #9727). It also changes posted text.
- A copy of `ways` of the open PR #9905: it moves the letters of the pose. The
  fractions of each way are in their own function here (`verify::turn_ways`),
  so that the two laws can share it when both are on `main`.
- Only the six orders of one axis after the other, for a rate that is not
  stated: they are the edges of what the axes can do. In a sweep of poses (17
  of A, 6 of B, two nests, three holders, two clearances) over a round bar no
  strike was only between the orders. With a thin blade as the work there is
  one (`a_strike_between_the_orders_is_read`).
- A hold of each turn on a machine with a rate that is not stated: it holds
  right jobs (the near side of the bar).
- A reading of the given script alone: the clause of #9876 reads the post of
  the document too, and one gate cannot follow two rules.

**The tests at the post state their first pose.** On a bar with a flat, the
first ring of a Rotary Contour is one ball radius past the free end, where the
ball only touches the bar. The last digit of the mesh then decides which
stations it keeps, and so where the path starts. On one host, nine meshes
that differ in the last digit gave seven different first poses, some that
strike and some that are clear. The law gave the right verdict for each of them. A pin
that takes the pose from the planner thus reads a different job on each host.

**Limits.**

- Where the first rapid is at the clearance height or higher, the post writes
  no X/Y move before it. X and Y then go together with the turn, from a place
  that the job does not know. The turn is read at the target X/Y.
- Fixtures are not read on this turn, only the part and the stock (#9993).
- On a table that turns, the tip is read on the programmed line, as in the
  other rotary laws.
- The other 5-axis kinds are not read here.

**Cost to change later.** Small: one file in `sim`
(`verify/rotary_first.rs`) and one in `app` (`operation/rotary_first_law.rs`).
