## #9421 - The second read of the rapid law reads the true round of a bar that lies

**What was decided.** The second read of a sideways rapid (`uncut_in_capsule`,
#9318) runs one more time where the stock is a declared round that lies on its side
or leans. In that run the stock is the bar itself (`Ground::Bar`), with its exact
height over each point.

- The first run, with the outline and the one top of the stock, does not change. The
  new run stands beside it, so no rapid that was held before is clear now.
- A square of the read is dropped where the bar has no metal in it, or where the
  tool is over all metal in it. `RoundBar::top_near` gives that bound, also on a
  bar that leans, and `RoundBar::shadow` gives the box around the bar. A test
  compares the two with the exact height.
- The run has the tolerance of the march of #9335 (`z_tol`), so the two reads agree
  about a rapid that touches the bar.
- The slack of #9318 (a cut counts as one gouge tolerance wider) and its limit of
  squares are the same.
- The word of the salt in `stamp_9335` is a new one. The operations that can hold
  such a rapid are the same as in #9335, so they read Stale one time and no other
  operation does.

**Why.** The march finds a core only where one of its samples is in it. The second
read finds the thinner ones, but it knew only the mesh: its outline, and its highest
point. With a side of the mesh on top, a bar of 100 mm is 0.24 mm higher than that
and one of 300 mm is 0.72 mm higher. A rapid between the two heights was not read a
second time at all.

**Measured** (Linux, debug; the tests are in the branch).

- Law tests in `crates/sim`: without the repair, 279 of 480 rapids through a core
  over the mesh had no finding, and 104 of 120 through a web beside the outline.
  With it, none is missed, and the rapids 0.001 mm over the bar and 0.02 mm beside it
  stay clean.
- Whole jobs (a Circular with ring links, bars of 100 mm and 300 mm): 42 of the 72
  jobs have a link through metal. Without the repair the finding for that link is
  missing in 12 of them. With it, none is missing.
- No job of the 72 posted with a link through metal, also without the repair: in
  each of the 12, a different rapid of the same path was held. Thus the priority
  stays P2. The law tests show that the read itself was blind, so a path without
  such a second rapid would have no finding.

**A tool that leans** (review of the PR). A held rapid of a leaning tool is read
again with the part and with samples on the axis of the tool. That reading knows
the mesh of the bar only, so it cleared a rapid through a thin web. Now
`rapids_posed_bar` asks about the bar before the finding is dropped:

- The rapid stays held when the posed tool goes through metal of the true bar that no
  earlier cut took. The tool alone decides which part of a column it meets: the low
  side of a leaning tip is under its centre, so no height of an upright tip is used. It is asked only about a
  rapid that the first reading held, so it adds no new kind of finding.
- It reads the exact top and the exact underside of the bar. The air under the side
  of a bar is air, so a tool that leans away from the bar stays clean.
- What an earlier cut of a leaning tool took is gone (`posed_cuts`). The rest model
  reads each cut as an upright one, so the metal that the flank took was still there
  in it. A rapid that left such a cut was then held for no reason. A piece of metal
  is gone only where one earlier cut, at the pose that the tool had, went through all
  of it, deeper than the tolerance. Only the cutting part of the tool gives that
  credit, and an undercut tool gives none. Where the tool turns along the cut, the
  credit is smaller by the most that the tool strays from the pose that is read. A turn
  from or to a tool that is level or points up can go either way round (#9729), so only
  its end gives credit.
- A rapid straight back along its own cut is clean at each length. Where one straight cut
  at the same pose had the whole way of the rapid, the cutting part of the tool meets no
  metal there, and only the shank is read. Without this, the seam between the cut and the
  metal beside it is as long as the way, and the limit of squares held a clean rapid. An
  undercut tool and a tool with a pilot do not get this credit.
- The whole way is read in coarse squares first. A hit at the end of a long way is found
  soon. The order does not change the answer.
- The read has the limit of squares of the second read. Past it, the rapid stays held.
- The stamp needs no change: `stamp_9335` covers the operations with a tilted tool.

**Considered and dropped.**

- The true top in place of the mesh's top, with the outline: the outline has one
  height, so a hop beside the top line and over the round is held.
- More samples in the march: the reason is in the decision of #9318.
- A new stamp module: it would repeat the condition of `stamp_9335`.

**Limits.** A rapid down has no second read, on a bar as on each other stock. The
sliver of an *upright* round is still read by the march only (#9318, #9289).

Metal that two or more cuts of a leaning tool took together, and no one of them alone,
is read in pieces of 0.01 mm of height, at the middle of each. Past the limit of reads it stands. So a rapid can
be held there for no reason, but none is cleared.

A leaning tool on a stock that is not a lying bar still has the second reading with
samples on its axis only, as before this change. The first reading looks under the
tip, so metal that only the leaning side of the tool meets, outside the footprint
of the tip, is not in it. Both limits are older than this change.

The rest model takes all metal over the tip line of a leaning cut for gone, on a bar as
on a block. So metal that still stands beside the high side of that cut can be read as
air, and this read can miss a rapid through it. This is older than this change (#10002).
Law (d7) reads the cutting part of a leaning rapid against the place that the leaning
cuts really took (#9395), so it is the law for that metal.

Where the pose turns along the rapid itself, each piece of the way is read at the pose
of its middle, with no allowance for the turn in the piece, and in one way round. The
older second reading does the same.

**Cost to change later.** Small: one enum in `rapids_capsule`, one module for the
leaning tool, three functions on `RoundBar` and one word.
