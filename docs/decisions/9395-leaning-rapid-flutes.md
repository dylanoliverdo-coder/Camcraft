## #9395 - A leaning rapid is read with its flutes, and what a leaning feed cut is air

**Decided.**

- The law of #9056 (`sim::verify::rapid_stack_lean`) now reads the flutes of a
  leaning rapid too, at each pose and at each height of the tip. It names the
  rapid with `RapidInStock`, the word that law (d) has for the cutter, and the
  post refuses it. Where the shank or the holder is in the stock too, the rapid
  keeps the one word of #9056, `ShankHit`.
- The flutes are one convex solid of revolution with the real tip
  (`Cutter::atoms`): flat, bull, ball or point. A vertical line through it is
  found by bisection, and its lowest point is read at its own place. A pilot
  (a counterbore) is read as the plain cylinder that holds it.
- What the flutes of an earlier leaning feed of this path cut is air. #9769 brought
  the one reader of those cuts (`rapid_stack_lean_cuts::LeaningCuts`): the exact
  space that the tilted cylinder and a full ball sweep. This change adds two things
  to it and has no reader of its own.
  - The tip that is no full ball: a bull nose, a point. `LeaningCuts`
    started its cylinder over such a tip, so the lowest 1 mm of a slot that a bull
    nose of corner 1 mm cut counted as metal, and a rapid back through that slot
    was refused. Now what the cylinders leave of a column is asked in the convex
    body of the flutes: the two ends of the piece in one straight cut prove all of
    it. A pilot, a drawn outline (choice 4 of #9769) and the shortened pieces of a
    turning cut get no such credit.
  - The model excess on the cut, see below.
- That air is counted for the shank and the holder too: it is the same metal.
- On a run up the own axis the far end of the flutes is one more far end. Its
  finding is `ShankHit`, as for the other bands of that run.
- A straight rapid that starts where a cut under the same pose ended may scrape
  the wall of that cut by 0.2 mm (`SCRAPE`). A tool that lies over leaves the
  wall standing over its widest line, so a lift up Z goes through it. The swarf
  and flowline jobs of the test suite lift like that and scrape 0.18 mm or less
  of raw stock. They keep their verdict. 0.2 mm is the finest cell of the law's
  lattice, and #4855 lets the edge keep the engagement of its cut on the part in
  the same way. The 0.2 mm is for the wall of that cut only: a point that the cut
  just before the rapid came within 0.2 mm of. All other stock is read in full, so
  a rapid after a feed in air has no allowance at a raw wall. Each other rapid is
  read in full.
- The rapid and the cuts of its own path are read with the same model excess: it
  is the same tool. With the excess on the rapid alone, a rapid back through its
  own slot was refused from 0.0125 mm of excess. The tool without the excess must
  also be in the cuts without it. So the excess hides no thin wall between two cuts
  that the real tool meets.
- A turn that can go two ways round (#9729) is read both ways for the flutes too:
  the two readings take the places of the rapid from one function.
- Where an operation ahead leans, the column engine refuses the whole program
  ahead. This law then reads the upright operations ahead alone
  (`rest::upright_sure`): a cut that is left out only leaves more stock. Without
  that, the second of two leaning operations was refused for metal that a Face
  took away. Only this law reads that grid. The laws of `main` do not change.
- The grid of the program ahead keeps a whole cell where no cut alone takes all of
  it. So a good edge pass after a face and a profile was refused for one cell at
  the edge. Before the law names a point on that grid, it asks the proof of #9581
  (`DiveProof::cut_ahead`) for the square of one cell about the point. The tool
  is not at one height over that square, so a square with no proof is divided into
  four, each with its own height of the tool, down to the gouge tolerance of
  0.01 mm. There is no such proof beside a leaning operation ahead, a carried
  stock or a turned grid: the whole cell stands there.
- The cuts before a rapid are asked from the latest one back, and the search stops
  when the column is covered. The heights of all bands on one line are asked as one
  column. A corner of the lattice is read one time.
- #9812 keeps a finding of the upright disc where the half cell round a point is not
  proved to be cut. That stays for the shank and the holder, and it reads them alone,
  as before. The flutes do not get it: they are as wide as their own slot, so no
  rapid back through a slot could be proved. The proof of the program ahead
  (`cut_ahead`) is in that reading too, because it holds for the whole square about a
  point. In the half cell proof a bull nose or a point gets no credit for its tip,
  and the model excess stays on the bands alone.
- A lift that scrapes more is refused. A Multi-Axis Contour that leans 60 degrees
  over an edge with 5 mm of raw stock over the part does that: 0.4 mm wide and
  6.8 mm high. The job that shows it was refused before for a different move.
- Each multi-axis operation that is not a rotary one is stale one time
  (`stamp_9395`), as in #9056.

**Why.** Law (d) reads the cutter as an upright disc about the tip. For a leaning
rapid that it convicts, `rapids_posed` reads the centre line of the tool only. So
the rim was read by no law: beside the tip, under a tip that rides over the
stock, and where the flutes lean into stock beside which the tip stands.

**Dropped.**

- Discs in `rapids_posed::in_rest`, the first repair that the issue names. That
  function is asked only after the upright disc convicts, so it can not find a
  rim under a tip over the stock, or flutes that lean into the stock.
- The flutes as a plain cylinder: a ball that rides 1 mm over the stock at 45
  degrees would be refused.
- The poses of a feed as a full solid model of the stock: exact, and much more
  work for each rapid.
- A list of poses for the one column that is in question, the first form of this
  change. The swept space of #9769 is exact between the poses, and two readers of
  the same cuts can disagree.
- The span of the convex body along the whole cut, as for the cylinder: a search in
  a search. The test of two points is one search each.
- No finding on a lift out of a cut: it hides the 0.4 mm lift above, and a deeper
  one. No allowance: it refuses swarf jobs for a scrape of 0.18 mm.

- One height for the whole square of a cell: the height at its centre refused the
  edge pass at the corner of the part, and the largest height hid a contact of up
  to half a cell.

**Cost.** Optimized build, one path of ball passes with a lift after each: 40
passes 2.1 s, 160 passes 9.7 s, no lift named. A bull nose of corner 1 mm: 0.9 s
and 4.0 s, each lift named.

**Not covered.** A line where two cuts ahead only touch is not proved to be cut
(as in #9581), so a rapid over it can be refused. A scrape of 0.2 mm or less on a lift out of a cut is in the
stock and gives no finding. What goes past the 0.2 mm is found on the lattice, so
a strip of it that is thinner than half a cell can pass too. A corner of
a bull nose that only two cuts together cleared, or that only a turning cut
cleared, can still count as metal: that refuses, on the safe side. A sliver of
stock thinner than half a cell can
pass between the points of the lattice. Metal that only a leaning operation ahead
cut still stands for this law, and after a setup turn so does the metal that an
upright operation cut beside a leaning one: such a rapid can be refused, on the
safe side.

**Cost to change.** Small: one module in `sim` and one stamp.
