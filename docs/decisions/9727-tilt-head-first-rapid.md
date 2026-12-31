## #9727 - The first rapids of a tilted plane on a machine whose head tilts

**What was decided**

- The check refuses. The program does not change. A new law
  (`crates/app/src/operation/first_traverse_head.rs`) reads the first rapids of a
  3+2 plane where each tilting rotary is in the head:
  1. The upright tool crosses X and Y at the clearance number, as a Z of the
     machine. That Z must be over the stock and the fixtures. The finding is the
     known `FirstTraverseLow`, with the world heights.
  2. One rapid goes to the tilted start and turns the head. The whole tool is swept
     along it against the start stock and the fixtures. The finding is new:
     `HeadTurnHit`. A control can move all axes in proportion, or each axis at its
     own rapid rate, and the law reads the two ways. The rates are the ones of the
     machine file. Where one is not stated, the two ends are read: Z before the
     head, and the head before Z.
  3. The posts write a second form (`xyFirst` in `fanuc.cps` and `doosan-dnm.cps`).
     Where the start is at or over the clearance height, there is no block with X and Y
     only. The upright tool goes up to the Z of the start, and one block crosses X and Y
     and turns the head: `G00 X0. Y-15.05 Z49.192 A45. B0.` The first X and Y are not
     known, and an axis can be there before a different one. The lowest point of the
     leaning tool on the way must thus be over the stock and the fixtures, at each X and
     Y. The finding is `HeadTurnHit` again. The two reviews of #9905 at `c8d11c4484`
     measured such a job 1.5 mm deep in the block with no finding.
- The law reads the clearance number that the post writes: the height resolved in the Z of
  the setup. For a height that is not a fixed number (for example 15 mm over the stock),
  the height along the tilted tool is a different number. A form of this law read that
  one. It held a clear job, and it missed a clamp that was over the posted number (a
  review of #9905 at `494b761476`). The finding names a number in the Z of the setup, to
  be set as a fixed height. A fixed height is the same number along the tool, so the
  start can move with it. The law then reads the new start.
- A start that is 0.0005 mm or less under the clearance height is read as one that is on
  it. The post reads the start from the CL text, which rounds it to 0.001 mm, so it can
  write the second form for such a start. The law compared the numbers that are not rounded, and a job with
  its start 0.0001 mm under the clearance posted 4.28 mm deep (a review of #9905).
- There is a third order of the first blocks since #9963. At the first section in a new
  work offset, the two posts cross X and Y at the lift height, and then go down to the
  clearance and turn the head. X and Y are then known. The law still takes them as not
  known, so it is on the strict side there: it can hold such a job that has air. A
  review of #9905 measured that for 113 of 611 such random jobs. The way round is the
  height that the finding names. To read the known X and Y is #10172, not this fix: it
  lets more jobs post, so it needs its own proof.
- The start is the end of the first rapid, not its first point: a post writes only the
  end of a move. The two are one point where the path starts on the clearance plane. A
  first rapid that goes down ends at a height that no clearance moves, so the search for
  a clear height does not move it.
- A path that opens with a feed is held with no height named. The post would turn the
  head in that feed. No kind makes such a path (`PathBuilder::approached`, #690).
- The two ways go in the joints that the post writes (`Chain::solve`), not in the
  letters of the plane (`crates/post/src/machine/head_turn.rs`). On the shipped
  "Tilt-head 5-axis", A carries B, so a plane at A84 B-88 is posted as A89.79 B-5.996.
  The end pose is the same, and the way to it is not. The last pose is taken from the
  joints too: B 180 and B -180 are one pose, and the sweep, which turns in pose letters,
  read a full turn between the two and held clear jobs (the pre-read of #9905). The first form of this law read
  the letters, and such a job posted 1.96 mm deep (review of #9905).
- The finding names a clearance height that is clear, in whole mm. The law reads that
  height as it reads the one of the user. It is not a formula. A height over the Z
  travel of the machine is not named. The travel is in the program and the heights are
  in the world, so the Z of the WCS origin is added to it.
- The text says "at which this turn is clear". A different law can still ask for more
  at that height, for example for the tilted tool over a fixture.
- The law runs in the live read (`first_traverse_live`). The post, `verify`, the
  Checks tab and MCP all use that read. Generation does not store the finding, so no
  stamp moves and no saved operation gets stale.
- The clearance height counts, not the higher first point, for the traverse. Fanuc
  writes the clearance in the `G43` block at an unknown X/Y, before it goes to the
  higher one (the same reason as #9585).
- A clearance on the exact top is held too, because the posted number is rounded
  (#9272).

- For the turn, a depth of 0.05 mm or less in the stock is a touch, not a hit. A
  facing pass starts with the flank on the edge of the stock, and the sweep makes the
  tool up to 0.25 mm larger between two poses, so an exact touch reads as a hit. A
  hit is thus read again in smaller steps, from 0.05 mm down to 0.002 mm. A fixture has
  no such allowance: it is read with the smoothing deviation, as in the fixture check,
  and also again in the smaller steps.
- Only the steps that the sweep does not call clear are cut and read again. "Clear" is as
  good as the distance search of the sweep: see "Limits" (#9941). But for that, a true
  strike stays in one part of each cut, so it is held.
- The first read takes steps of 0.5 mm in the joints. Between two steps the sweep turns
  the tool in pose letters, which can be 0.25 mm off the posted way. The first read is
  thus made that much larger. This is a reserve: no test and none of the random jobs of
  the reviews has a strike that is lost without it.

**Why**

- A refusal is safe for each post. A change of the first moves is a change in each
  post that writes this order (Fanuc and Doosan DNM), and each of them needs its own
  check on a control.
- The sweep is the one that the fixture check uses for each posed rapid, so the two
  cannot disagree.

**What it does not read**

- A machine where a table and a head both tilt. The part then stands at an angle
  that the program does not state when the head turns. The posed law (#3084) reads
  the traverse there, not the turn.
- A rotary that does not state if it turns the part.
- The multi-axis kinds. Their first pose is a move of its own kind.
- A script of the user that declares `rotariesBeforeTraverse`: it turns the head at the
  safe Z. It is taken at its word, with the note of #3100 on the path. A script that does
  not declare it is read the strict way.
- No shipped post is in this list. Fanuc and Doosan DNM are the two that write a tilt of
  the head, and the law reads the two. Haas and Tormach PathPilot declare the order, but
  they refuse a tilt that the head makes, as LinuxCNC and the other posts for a table do
  (#9864).

**Dropped**

- A post that turns the head at the safe Z first. It is the better program and has its
  own issue (#9861). The way round for the user is a higher clearance until then.
- A second number for the Z of the upright tool. The user then has two clearances for
  one plane.

**Limits**

- For a start under the clearance height, the tip stays over the start in X and Y while
  the head turns, as with tool centre point control. A control that starts one axis later, or an override of one axis, can
  take a way between or outside the two that are read.
- The multi-axis kinds: a Rotary Contour can have the same fault (a comment on #9727).
- The distance search of the sweep can be wrong on the two sides until #9941 is repaired.
  For a leaning tool it can say "clear" in the metal. That was shown for made-up solids
  and not for a job: the 225 random strikes of a review of #9905 were all held. It can
  also end without a proof where there is air, and no proof is a hit. The read of the
  lowest point (3) does not use that search. The first form of this law held jobs
  with 0.1 to 5 mm of air for this reason (the reviews of #9905). The smaller steps read
  such a place again and take most of these holds away, not each one. The text says
  "can go through" for this reason.
- The read of the lowest point knows no X and Y. It holds a job whose tool would come from
  a side with no metal, also with some millimetres of air. A higher clearance clears it.
- The turn is read at the place of the operation only. A pattern folder makes no other
  place: its copies refuse a tilted move (`TransformError::TiltedMove`), so the post
  stops. If copies of a tilted operation come, this law must read each of them.
- The named height is not always the lowest one. The search doubles the raise and then
  halves the interval, so one false hit can take it past a lower clear height.
- What stands round the setup's own stock (#9164) is read as one box. A start inside
  that box is held, also where an earlier cut made it free.
- The law reads the stock at the start of the setup. It does not take away what a cut
  ahead in the same setup removes, so it can hold a turn that has air. The law of the way
  up (#9847) does read the cut ahead. A job can thus be clear for that law and held by
  this one, where the head turns through metal that the cut ahead took away. The way
  round is the higher clearance that the finding names: in the tests of #9847, four
  such jobs are held at 76 mm over a block of 70 mm, and they post at the named 93 mm.

**Cost to change later:** small. If a post turns the head first, it declares
`rotariesBeforeTraverse`, and the law does not read it.
