## #9406, #9415 - A facet of a carried model is halved until air is proved

**What was decided.** The read of #9373 asked one or a few points in each grid cell
of a facet. A strip that a cut leaves (#9406) and a post with a sloped top (#9415)
could stand between those points, and a low rapid through them posted. Now a facet
that stands out of the box is halved until each part

- is proved empty by the record of the stock (`Body::classify_region`), or
- has a point that stands, which puts it in the box, or
- is 1/16 of a grid cell wide.

The parts smaller than a cell of all facets are halved in turn, one size after the
other. So a higher top with no proof (a bull mill took it away) does not use up the
small parts of the other facets: an 8 x 8 mm top did, and a wall of 0.05 mm posted.
The raw corner of a part is used only for a part of one cell or less. In a large part
the point that is asked is up to some millimetres from that corner, and a peak that a
cut took off came back into the box.

One path does this for level and sloped facets, with and without a turn, and in a
pattern folder. No part is left out because a column covers it.

**What was dropped.**

- To ask the corners also when the middle was cut away (the repair in #9406), and to
  leave a cell out only below a level facet (the repair in #9415). They close the jobs
  of the two issues. A strip between two slots touches no corner and no middle, so it
  would still post.
- To count a part as metal when no proof is found. Two slots that end on one line, and
  each cutter that is not flat, give no proof where all metal is gone. A clear job
  would be refused.

**Limits.**

- A strip under about 1/32 of a grid cell (0.02 mm for a 12 mm cutter) can be missed.
- One read halves at most 20,000 parts that are smaller than a cell. After that it asks
  only the corners and the middle of the parts that it has. That occurs where many
  parts have no proof: a top of more than about 50 mm2 that a bull or ball mill took
  away with 12 mm cutters (by arithmetic). The larger that top is, the wider is the strip that can be
  missed, up to the points of whole cells for a very large one.
- The limits of #9373 on a turn that is no quarter turn and on an open mesh stay.
- More clear jobs are held. The box of a carried model is over the whole plan, so a low
  rapid beside a piece that stands is held, also when the tool does not come near the
  piece. That law is not new, but `main` did not see the thin pieces. In the grid of the
  review of #9455, 265 of 2600 jobs posted on `main` with no stock near a rapid, and are
  held now (#9551). A Retract over the piece posts.

**What it costs.** Debug build, one read: 0.3 s for a flat top of 108,536 facets that
was faced away, 1.2 s for the same top with the proof switched off, and 0.6 s for an
80 x 80 mm top after a turn of 30 degrees. The answer is kept, as before. Each stored
path that takes a model from an earlier setup reads out of date one time.

After a cut of a bull or ball mill there is no proof of air, so the read uses up its
20,000 parts. The review of #9455 measured Generate of a slot and a drill (debug): the
median went from 65 to 1603 ms, the longest was 10 s. Fewer parts would miss wider walls,
so the limit stays. The repair is a proof for those cutters (#9460).

**A copy beside a wall.** The review of #9455 has a job that `main` held and this change
posts: a 118 degree drill, 12 mm, at Z29.5, 5.25 mm beside a wall to Z30, at the third
copy of a folder. That program is clear: the cone of the drill is at Z32.65 there. The
first place is read with the cone (`Cutter::lift_at`). The reading at a copy takes the
cutter as a cylinder, but it does not read metal in the box of the first place. The box
of `main` ended under the wall, so the cylinder was read against the wall and held the
job. A test pins the clear job, a higher wall that the cone meets, and a flat end.

**To change it later.** `LEAST` and `FINE` in `rest::across::round_rim::unseen` set
the two limits.
