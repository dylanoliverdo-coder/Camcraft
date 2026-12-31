## #9392 - The box over a carried stock holds the cusps of a side

**What was decided.** #9365 moves each side of the box over a carried stock out to
the face that an earlier setup cut. It read each grid line at its centre. The top of
a cusp, a ridge or a slope can stand between two lines, so the box still ended up to
0.2 mm in the metal behind a 12 mm ball. Now `Body::side_reach`
(`camcraft_sim::stock_sim`) finds the side.

- It reads the exact record of the cuts at three places in each cell. The places do
  not repeat with the grid.
- Where two places beside each other do not agree, it reads closer between them. It
  stops when no metal between two reads can stand more than 0.005 mm past the side.
- A place where the metal ends inside the last column is read on for one cell. The
  first form stopped at the column. Three slopes there gave the same number, read as a
  level face, and a ridge between them stood up to 0.16 mm past the side.
- There is one more read between two walls of the cuts that stand closer together than
  the reads of a cell. A rib with upright walls on a level floor can stand there. The
  places of the walls come from the reach of each cut (`Cut::reach`).
- There is also one read on each side of each wall, 0.001 mm beside it. The bound for
  the metal between two reads (half of their distance times the steepest flank) is for
  metal with a flank on its two sides. A tooth with one upright wall has a flank that
  rises over the full distance. Without these reads the side was up to 0.4 mm in such a
  tooth. A wall that more than one level cut is read one time. No read is on a wall: the
  bound is not right beside it. The inner side of an arc (a contour round a boss) and the
  two ends of an arc or a slanted move count as walls too.
- Three reads that agree make a level face only where no cut that can leave a flank comes
  near. Two valleys of a cone can have the same height at the three places, with a ridge
  between them up to 0.44 mm higher. A flat tool on one level leaves no flank, and a
  straight level move leaves one only at its two ends.
- The cuts alone also limit the metal (`side_cap`, review of #9408). A cut that comes in
  against the side leaves nothing past its own floor. The lowest of these floors is a
  limit for each strip of the side, from straight, slanted, sloped and round passes. No
  ray is read where that limit is not past a read that is done. The first form had this
  for straight level passes only. A side that a 2D Adaptive with a corner radius cut was
  then read to the last 0.0025 mm: Generate of one drill did not end in 12 minutes. The
  same job (8,851 moves) takes 2 seconds now, in a release build.
- Before the reads, the same limit is asked for wide strips of the side: the full side, then
  its halves, down to eight cells (third review of #9408). A ray across the passes of a ball
  finish meets each ridge, so each read was slow, the work came to its limit, and a clear hop
  beside a face of 40 x 40 mm was refused. The ridges are the same at each place of such a
  side, so one strip shows them all. A strip counts where the cuts leave no more than 0.0025
  mm past what stands in its middle. The side is then the limit that the cuts give, which is
  never under the metal. Moves in line that go on without a gap are one pass for this limit:
  the numbers of a real finish differ in the last digit, so 0.000000001 mm counts as in line,
  and that much is added to the limit.
- The work on one side has a limit: 4,000,000 pieces of rays, where a piece beside a
  cone, a helix or a slope with a corner radius counts 16 or 48 times, because its
  distance is searched. The read that comes to the limit is finished. After it, no ray is
  read. All that is open counts as metal up to the limit that the cuts give there, and up
  to the uncut stock where they give none. So the side can only be too far out then.
- Metal can stand further out behind a pocket or a slot. A read that started inside found
  the air of the pocket and stopped, so a wall 1.15 mm thick was missed. Where a cut is
  not open to the side, a read looks from the blank inward, in steps of half a cell and
  between each two walls of the cuts.
- A level face keeps its exact place, so a rapid 0.05 mm clear of it still posts.
- A side can move out by more than half a cell. A steep ridge between two lines can
  stand there. No side moves past the uncut stock.
- The rays of these reads run along the grooves that they come near to. An exact ray
  there cuts itself into very small pieces, spends its budget and is slow (16 to 68
  seconds for one body in a debug build). So `Cut::keep` takes the shortest piece as a
  value, and a read coarser than the exact one ends early beside a convex solid: the
  distance to it is convex along the ray, so three values bound it from below. What is
  not proven to be cut stays metal. The exact reads (`RAY_EPS`) do not change. The same
  bodies now take 17 and 71 milliseconds.
- The read of the metal that no column shows (#9406) asks single lines of the same record.
  An exact line that misses a groove by less than 0.001 mm can spend its budget, also in
  the air that the next groove made. It counted as metal, and a clear rapid 1.9 mm from
  there was refused. Such a line is now read again with the coarse read
  (`Body::settled_spans_at`). That read removes only what a cut surely took, so it holds all
  the metal: a line is air only where nothing at all is left of it. A line that both reads
  refuse still counts as metal.
- The refused lines of one such read share a limit of work (`REFUSED` in `rest/unseen.rs`,
  review of #9408). A line that is air proves nothing about the part of the stock around it,
  so the part was halved again, up to 20,000 times, and each half asked up to five more
  refused lines. Generate of one drill did not end in 8 minutes on a stock from a model that
  a 2D Adaptive cut. After the limit a refused line counts as metal at once, as before this
  change: the box grows over it, and a clear rapid can be refused there.
- Each search that halves an interval ends where no number stands between its two ends, on
  the outer side (review of #9408). Two numbers at 1e12 mm are 0.0001 mm apart: a search to
  0.000001 mm did not end there.
- The box of a carried body is kept with that body (`rest::carried_cache::side_reach`),
  so it is read one time and not two times for each operation of the setup. It is kept
  for the body itself and not for the key of its cuts: a new body is always read again.
- Without a record of the cuts, the side moves by half a cell, as before.

**What was dropped.**

- The half cell on each side. It refuses a clear rapid, and it does not hold each
  ridge: the metal can stand further out.
- The half cell only where the lines beside each other differ. Cusps with a pitch of
  one or two cells give the same height on each line.
- A change of `Body::holding_bounds`. The size of a stock "From previous" and the
  setup sheet read it also, and this issue is about the rapid law.

**What it costs.**

- Each stored path in a setup with such a chain reads out of date one time. The salt
  is a second one beside that of #9365, because a path from between the two repairs
  has the first one.
- About four reads for each cell of a side, and more near the tops of cusps. In a debug
  build, a body of 24 mm took 0.02 to 0.2 seconds with ball grooves and up to 2 seconds
  with cone grooves (measured before the limit of the cuts was added).

**What it does not cover.**

- A hop that is clear of the cusps by less than a cell can still be refused. The grid of
  the body can keep a column past the tops (0.2 mm in one row of the tests), and no side
  moves in from its columns (#9365). That is a safe refusal, and it was there before.
- A flank steeper than 4 mm on 1 mm (76 degrees). A rib with upright walls is held
  where its walls are edges of cuts along an axis. A rib or a tooth thinner than a third
  of a cell is not held where a turn by another angle leans the walls, or where slanted
  or round cuts cross and leave it between them.
- A read beside a level round pass ends up to 0.004 mm past the metal. A long side with
  ridges all over it that are not in line with the side can come to the limit of the work: a
  rapid that is clear can be refused there.
- A stock from a model that an Adaptive cut: a hop near the face, but clear of it, can be
  refused, as before this change. The limit of the refused lines is spent there.
- A piece of metal shorter than a film (0.02 mm) along the ray, as in each other read of
  a body. Where the rays cross a sharp ridge, the side is short by 0.01 mm times the
  slope at the most.
- Cusps with a pitch under a quarter of a cell.
- A body without a record of its cuts: a ridge between two lines can stand past the
  half cell there.
- The top of a face that a turn leans (#9351). A turn about the vertical that is no quarter
  turn keeps no record of the cuts either: a hop 0.1 mm in a corner posts there.
- `Body::holding_bounds` itself. It is short at cusps in the same way. What its other
  callers do with that size was not looked at here.

**To change it later.** `rest::across::round_rim::cut_side::held` is the one caller.
