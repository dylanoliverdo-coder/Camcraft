## #9327 - The check of the shank and the holder reads only what can change its answer

**What was decided.** At 99% the program checks the shank and the holder
against the rest material: it takes the section of the part at each height at
which the path cuts, and tests the points of its outline. A 3D Finish gives
almost each move a height of its own, so a small part has tens of thousands
of heights. The check still reads each height. It reads less for each:

- A point outside the stock is left out before the search for the tool
  positions over it. It could never give a finding.
- The search for the height at which the part ends over a point starts at the
  top of the part there (`ColumnTops`) and not in the middle of all heights.
  The sections still decide. Where the material over the point is not one plain
  block, the full search is used as before. The short search has two more limits
  (reviews of #9980). A mesh that is not one closed shell (a hole, a crack, walls
  with no lids or with two sides, two bodies) always gets the full search: on
  walls with no lids the short one lost a rapid in the stock. And so does each
  mode in which law (c) does not read each plane itself (engraving, V-carving,
  turning and rotary work): there fewer reads could take the refusal of a section
  that can not be read away.
- A search cell tests its tool positions on compact data beside their numbers.
- The cells of the cut index are as wide as the tool's radius, not its diameter.

**Why.** Each part leaves the findings and their order as they were. Where
the short search runs, law (c) reads each plane, so a plane that can not be read
is named as before. The
measured job (a part of 7,248 triangles, 74,618 moves, 33,173 heights) gives
the same output. The generation takes about 10 minutes, measured beside other
builds. Before it was about 28 minutes, estimated from the first 1,200 heights.

**Dropped.**

- Fewer heights, or only some of the points: faster by far, but a point that is
  not read can hide a collision.
- To start the search at the answer of the point before: two neighbours are
  often at very different heights, and under an overhang the answer would
  depend on the start.
- Several processor cores: the cache of the sections is made for one thread.
  This is a separate change with its own issue.

**To change later.** Each part stands alone and can be taken out by itself.
