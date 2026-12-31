# docs/decisions/10034-block-in-screw-housing

## #10034 - A block in the screw housing of a vise gives a named hold

**What was decided.** A block that stands in the steel of the screw housing
of a built-in vise is a hold finding: "the block 'B' stands 5.000 mm in the
screw housing of the vise", with the refusal "take the block out of the
screw housing of the vise", and the post is refused. It is read in the same
place and the same hold as the bed (#9674, `seat_check_bed`): one rule for
each vise, asked once after the seat was judged, whatever the vise holds.

- The housing is the box of `vise::mesh`: all across the vise, from its
  front end `housing_length` toward the jaws, from the floor up
  `housing_height`. A vise with no housing (self-centering) reads none.
- The depth is how far the block must go to come out of the steel: up
  through the top, back through the face at the bed, out through the front
  end or a side - the least of those. The bottom is not an exit: under the
  floor is the bed, and the bed rule reads it.
- A share of up to `TOL` (the film, 0.02 mm) on any axis is none, as for the
  bed and the jaws: a stop on the housing, against its back face or at the
  front end of the vise posts the same program.

**Why.** No rule read the housing (the audit of #9721: 154 jobs with a block
more than 0.05 mm in it, all posted). The real block stands on the housing or
beside it, at another place than the program knows - the Prime Directive
failure of #9674 at a place #9721 left out.

**What was considered and dropped.**

- The depth as a height, as the bed gives it. Dropped: a stop that stands on
  the floor 5 mm into the back face of the housing would read the full
  housing height, not the 5 mm it stands in.
- A separate hold per place. Dropped: the bed rule already appends to the
  hold of its vise; one hold names every place of that vise.

**Not measured.** Whether the real block, on the housing, comes into the
cut. The hold refuses the post either way.
