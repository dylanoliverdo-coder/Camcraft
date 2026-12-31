## #9373 - The box over a carried model holds the metal that no grid column shows

**What was decided.** A setup that takes a cut stock from the setup before judges
its rapids against a box over that stock. The box comes from the grid columns. A
rib that stands between two column centres is in no column, so the box ended under
it by the full height of the rib, and a low rapid through the rib posted. Now each
facet of a stock from a model that stands out of the box is asked at its own place,
in the exact record that the body keeps (the closed mesh and each cut). What still
stands there is in the box (`rest::across::round_rim::unseen`). The four sides are
read in the same way as the top.

**Why the record, and not the highest uncut column.** The issue proposed to move
the top to the rim if the uncut columns do not show the rim at any place. That asks
one question for the whole stock. A wide boss of the same height answers "shown"
for the rib too, also after Setup1 cut the boss away, and the rib is lost again.
The record is asked at the rib. It also gives the height that is left of a rib that
Setup1 cut lower, and it does not hold a rib that Setup1 cut away.

**What was dropped.**

- A comparison of the cut columns with the uncut columns beside the rib. It holds a
  rib that was cut away at the height of the block, and it cannot tell a rib from a
  boss that is less than one cell away.
- A finer grid. It moves the size of the rib that is missed, and no more.

**What it costs.**

- After a turn that is no quarter turn the body has no record. The body before that
  turn is asked. So the cuts that the turned setup makes are not subtracted in the
  setup after it: all metal that they took off a stock from a model, a wide boss as
  well as a rib, still counts as stock. A clear rapid through that place is refused,
  on the safe side. The way round is a rapid over the raw top of the stock. The
  coordinator chose to keep this refusal in this change
  (https://github.com/NeoTech/Camcraft/pull/9384#issuecomment-8115552663), and
  `a_cut_of_a_turned_setup_still_counts_as_stock` pins it. The repair, a second record
  from the turned mesh with the cuts after the turn, is #9398.
- A stock whose mesh is not closed has no record. Its facets count as not cut where
  no column has them, which is the safe side too.
- What a cut leaves of a facet inside one cell, and a facet with a slope:
  `9406-strip-of-a-post.md` has the way it is asked now, its limits and its time. The
  answer is kept, so the next reads cost nothing more. A cancel stops the read.
- Each stored path that takes a model from an earlier setup reads out of date one
  time.

**To change it later.** Remove `unseen`, its call in `round_rim::bounds` and its
salt in `round_rim::write_salt`.
