## #9351 - The laws read a covering body after a tilted turn

**Decided.** After a turn off the quarter turns, the stock has two reads. The
exact read is the one of #5435: each column is read at its centre line. The
covering read is never lower than the stock, never higher at its floor, and never
narrower, in the full area of each cell. The laws read the covering one. What
shows, measures or holds the part keeps the exact one.

**Why.** After such a turn a face slants, and an edge can stand between two centre
lines. The exact read was up to 0.85 of a cell under the edge in the rows of the
issue. A first rapid 0.05 mm inside the stock then posted with no finding.

**Details.**

- Each column takes the highest top and the lowest floor of its five by five
  block, and a margin. The margin is `cell * sqrt(1.5)`, or
  `cell * (1 + 1/sqrt 2) * tan(tilt)` where that is less and each face of the body
  is proven level or upright. The proof is in the module text of
  `stock_sim/carry_cover.rs`.
- The proof of level faces is the record of the cuts: only flat end mills, that
  move level or straight down, in a block, an upright round, or a closed mesh with
  only level and upright facets. A cone, a ball, a corner radius, a ramp, each other
  mesh and a body with no record take the first margin at each angle. A ridge between two passes of a ball or a cone has no
  level face at its top. With the small margin, a first rapid up to 0.3 mm inside
  such a ridge posted at tilts of 1 to 10 degrees (found in the pre-reads of #9428).
- The smaller margin also needs the exact read of that record. The column hull that
  stands in for it (past the read budget, and for a mesh in a turn that slants) can
  miss the tip of a level land whose corner is turned in the plan view. It takes the
  first margin.
- A mesh had the first margin always, at first. After #9373 a hop 0.05 mm over a rib
  was then refused in a job that only turns about Z (a pin of #9373). A mesh is read
  exactly in that turn, so its level tops are not raised now.
- A turn about the tool axis raises nothing on a body with level faces. A quarter
  turn is not changed at all.
- #9330 judges the uncut block for a first rapid after a tilted turn. So a first rapid
  that is clear of the carried body, but under the top of the uncut block, is held by
  that law. The covering read still gives the finding inside the stock, with its height.
- The bodies that a carry keeps from before the turns still clip the result. So a
  part that is turned back is as tight as it was.
- The covering read is for: the stock of the job (`carried_stock`), the standing
  stock (`standing_top`, `standing_way`), and the grid of the operations before
  (`rest`), with its copies (`rest/highest`).
- The exact read stays for: the simulation and its display, the hold check, the
  rest mask, and the setup probe. The probe states the height of a face as a work
  offset, so a raised top makes that number wrong. The proof that two copies
  stand on one part (`rest/one_part`) is exact too: a wider body could meet
  itself where the part does not.
- A path whose stock came through such a turn reads Stale one time
  (`stamp_9351`). Other paths keep their stamps.
- #9336 moves the sides of the box out to the rim of the uncut stock. Its measure
  of the uncut stock (`round_rim::seen`) keeps the exact read: that one ends
  further inside the rim, so more sides move out. The rim repairs the box only.
  The columns that the other laws read need this change.
- The covering columns go up to two cells past the metal. The box over them ends at
  the rim, because no metal stands past the uncut stock. Without that limit a
  clear rapid beside a round that is turned about Z was refused (a pin of #9336).

**Considered and dropped.**

- The uncut block after such a turn. It is safe, but it refuses each start over
  stock that is really cut down.
- A margin only, with no wider block. It misses a cell at the edge of the stock
  whose centre line meets no material.
- The covering read for all. It moves the display and the volumes, and it gives
  the probe a wrong height.
- The margin for any turn at each tilt, for all bodies. It is simpler, but a faced
  block that is turned about Z then reads up to 1.22 cells too high.
- A small margin for a ramp, from its angle. The floor that a flat end mill leaves on
  a ramp is steeper than the ramp at the side of the tool, so that angle is no bound.
- A finer grid. It makes the error smaller, and not zero.

**Limits.** A web that is thinner than 1.42 cells can fall between the centre
lines, as it can before the turn. A start that is clear, but close over a tilted
stock, can now be held. On a slanted face the read is up to `3.71 * tan(tilt)`
cells over the stock (2.1 cells at 30 degrees), and up to `2 * tan(tilt) + 1.22`
cells where the margin for any turn applies. That is the usual case for a part with
a ramped entry or a ball finish, also when it turns about Z only. The body of a
second turn has no record, so it takes that margin too. A level land that ends in a
point sharper than a square corner is such a thin web at its tip. An example: the
drill of #5435 at 30 degrees had its R plane 0.57 mm over the stock, with a cell of
0.25 mm. It is now refused by 0.04 mm. Its test now has the R plane 0.3 mm higher.
The finding names the height.

**Cost to change.** Small: the bound is in one module, and each reader names its
read at one call.
