## #10215 - Thin metal between two straight walls that are not parallel

**Decided.** The search for thin metal (`side_feature`) gives lines of metal
between two straight walls at each angle up to 60 degrees, and not only where
they are parallel (`side_cross_geom::rib`).

- The width of the metal is a straight line over the place along the walls. The
  part that is wider than 0.002 mm and thinner than a cell is found from it. So
  there is no angle at which the answer jumps. For parallel walls the rule and
  both limits are those of #9670 and #9887.
- Over 60 degrees no line is made. There the metal is as wide as a cell in less
  than one cell, and the crossing of the two walls holds the rest.
- Under 0.002 mm the metal is the rounding of two walls, at each angle.
- Two salts, so that a path from before reads Stale one time:
  `tilted-carry-slanted-skin-10215` (`stamp_9351`) and `carried-cut-side-10215`
  (`rest::cut_side`), in the scope of the salts of #9887. The second one makes
  each project with an earlier cut and a turn that reads the body again go stale
  once, also the many that do not change: after a quarter turn a short rib moved
  the box of the sides by 2.28 mm.

**Why.** `main` asked for such lines only where the walls were parallel to
0.00006 degrees. A skin at the side of the blank that was turned by 0.0001
degrees gave none, read as air after a small turn, and a rapid through it posted.

**This replaces** the first known limit in the file of #9670 (two walls that are
closer than a cell, not parallel, and with no crossing near them).

**Known limits.** In each of these, thin metal can read as air after a turn that
is no quarter turn, and a rapid through it can post:

- Metal that a setup cuts which is itself turned by an angle that is no quarter
  turn. That turn drops the exact record (`carry_tilt`), so the next setup has no
  walls to search. This is so for a parallel skin too: 0.02 and 0.04 mm post.
- A straight wall and a round one, or two round ones, that do not cross.
- Two walls that were cut from two tool directions. The search compares the cuts
  of one direction, and the sides of the blank.

**Dropped.** A wider tolerance for "parallel": it moves the angle at which the
skin is lost. More places round each crossing: a skin at a small angle has no
crossing near it.

**Cost to change later.** Local to `rib`. A salt that is out cannot be taken back
without one more Stale read.
