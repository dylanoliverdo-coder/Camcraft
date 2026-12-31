# docs/decisions/10061-parallels-in-the-bed

## #10061 - The bed of each vise is asked for the bars of parallels too

**What was decided.** A pair of parallels with a bar in the bed of a built-in vise is a hold on
that vise, whatever the vise holds. #9674 did this for blocks. `seat_check_bed` now reads
parallels in the same pass.

- **Each bar is read as a block of its own**, at its drawn place, as #10057 does for the jaws. The
  two checks now take the bars from one function (`bed::blocks_of`).
- **The words**: "the parallels 'P' stand 5.000 mm in the bed of the vise". The depth is the
  height of the bar that is under the floor. Of the two bars the deeper one is said.
- **The seat stays where it ends the hold.** The seat of a vise that holds the stock lifts its
  pair to the floor. It is still offered. In each other case the advice is "lift the parallels
  out of the bed of the vise".
- **In a jaw and in the bed**: one hold has the two words. The jaws are asked first.

**What was considered and dropped.**

- To read the box round the pair. Dropped: a pair with one bar at each end of the vise is clear
  of the bed, and the box is not.
- To say nothing where the seat already says that the pair is off its floor. Dropped: a block
  has the two words there (#9674), and one rule for the two is simpler.
