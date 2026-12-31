## #9460 - A level cut of a bull or ball mill proves air

**What was decided.** The read of the metal that no grid column shows (#9406) halves a
part until the record of the stock proves it empty. The record had that proof for a flat
end mill only. A large top that a bull mill took away used up all small parts of the read,
and a wall of 0.05 mm beside it posted.

Now a level cut of a bull or ball mill is a proof too (`carry_round_cut.rs`). For a
rectangle, `d` is the distance of its farthest point from the path of the cutter:

- `d` is in the flat of the bottom: all metal over the tip is gone, as for a flat end mill.
- `d` is over the round corner: all metal over the tip plus the rise of the corner at `d`
  is gone. Some metal under that height can be gone too. The region is then read as
  "mixed", never as full.

The rise is `dexel_bull::corner_floor`, the same numbers that the exact record cuts with.
A test asks 7,200 regions of 120 random cut blocks, also turned over and turned by 90
degrees, and compares each answer with the exact record at 49 points.

The clearance check of a fixture on a carried stock reads the same regions
(`carried_boundary_scan.rs`). Its answers get closer to the exact record there too.

**What was dropped.**

- A larger number of small parts (`FINE`). It moves the limit and makes each read slower.
- A proof for a ramp, a taper, a drill point and a corner larger than the cutter. Each
  gives no proof, as before: the read then asks points, up to its limit.
- A proof for a round cutter that is seen from its side (after a turn of 90 degrees about
  X or Y). It also gives no proof, as before.

**Limits.** The limits of #9406 stay for the cuts of the last two points above: a large top that
only such a cut took away can still hide a thin wall.

**Readings.** Ten places of the wall for each number, debug. The numbers are the jobs that
post with a low rapid through the wall, with and without the proof on the same tree:

| Higher top (mm) | Wall 0.05, without | Wall 0.05, with | Wall 0.1, without | Wall 0.1, with |
|---|---|---|---|---|
| 8 x 58, bull mill | 6 | 0 | 0 | 0 |
| 18 x 58, bull mill | 6 | 0 | 0 | 0 |
| 26 x 68, bull mill | 7 | 0 | 2 | 0 |
| 8 x 58, ball mill | 6 | 0 | 0 | 0 |

A wall of 0.2 mm is held in each row, and all jobs with no wall post, with and without
the proof.

**What it costs.** Each stored path that takes a model from an earlier setup reads out of
date one time. The read gets faster: the 40 jobs of the first row went from 69 to 20 s and
those of the third row from 185 to 21 s, with other tests at the same time.

**To change it later.** `round_effect` holds the proof. Without it each round cutter gives
"no proof" again, and the read of #9406 is as it was.
