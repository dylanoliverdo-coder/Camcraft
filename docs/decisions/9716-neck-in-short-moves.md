## #9716 - A column that the cutter passed is clear only up to the flutes

**Decided:** Law (c4) and its re-reads (`sim::verify::kerf_reach`) read what an earlier move left of a column with the length of the flutes (`kerf_left.rs`). Each earlier cut takes one span out of the column: from the lowest point of the cutting edge over the column to the highest point of the tip while the column was within its radius, and the flute length over that. What no span takes still stands. A neck thinner than the cutter is now found in stock over the flutes in a path of short moves too.

- The order of the cuts does not matter, and a path in short moves gets the answer of the same path in long moves: named or not. The count of the findings is not the same, because each move has its own.
- A round corner or a point stands higher over the tip out from the axis (`Cutter::lift_at`), so the span starts at that height and not at the tip. The pre-check of the PR found this: with a bull nose or a ball in levels one flute length apart, the ring of stock under the corner of one level stands over the flutes of the next one, and the neck rubs in it. `main` posts such a job too. On a slope the lowest tip and the nearest one are two places. The height is read at places where the tool was, and never as the best of the two, which would clear a ring that stands.
- The turns of a helix join when each falls by less than the flutes. A first version took the bottom of a span from the rest model, which proves only the high end of a move down. It left gaps that are not there, and refused a sound external thread with a single-form mill (`thread_boss`).
- A move down cuts from its high end. A plunge, a ramp or a helix from over the stock, in long or in short moves, still clears its columns.
- The rest model still decides under the first span. Against the reading before, a column can only stand higher. No finding of `main` goes away.
- The one function serves all its readers: the law, the re-read against the program ahead (`prior.rs`), the re-read against the solids (`kerf_stock_top.rs`), the copies of a pattern folder (`feed_there.rs`) and the skin bands of law (c5).
- A finding that only the new reading gives says nothing of a holder or a shank wider than the cutter. The re-read against the program ahead asks it only the question of law (c4), and law (c5) reads the wide bands after it. Without this, a slot that two programs had cleared together was refused for its holder. The re-read against the solids stays as strict as it was: each wide band must end over the solids too.

**Why:** The Prime Directive. A 3D Finish 22 mm deep on 8 mm of flute, with a neck 1.7 mm thinner than the cutter, posted with the neck in solid stock.

**What is out of date:** An operation whose shank or holder is no wider than the cutter, or wider by no more than the tolerance (law (c5) asks the same question of such a band), and can go under the top of its stock is made again one time (`stamp_9716.rs`, the conditions of #9000). No other stamp moves.

- The stamp reads the cutter that the laws read, not only the stated numbers. A neck that is drawn on a tool (#852) counts, also under a stated shank that is wider than the cutter. The second pre-check of the PR found this: a path saved by `main` with a 10 mm shank and a 4 mm drawn neck stayed current and posted.
- The same fault was in a Face. It plans with the widest sweep of its mill (#8826), so a shank between the typed diameter and that sweep is in the kerf. It counts now.
- The two readings only add bands to the stated ones, so an operation that had the salt keeps it. The salt of #9000 uses the same function. A band that is wider than the sweep is wider than the typed diameter too, and a drawn neck is not wider than its shank, so no stamp of #9000 moves. (The neck of a T-slot can be wider than its shank, up to its head. Its own operation has no such salt.)

**Saved examples:** 12 stamps in 6 example projects are renewed. For each one the old stamp is the digest without this salt, so nothing else changed. Each one generates again with the same moves and the same findings (the five-axis case to 4e-15 mm).

**Considered and dropped:**

- To change `Rest::surface_before` itself. Each law reads it, the rapids and the gouge laws too, and the issue is about one of them.
- To read a neck as wide as the cutter. It refuses a relieved tool beside a wall that it clears.
- To start the span at the lowest tip plus the rise of the edge at the nearest place. It is short, and right on a level. On a slope of 1 in 2 it clears up to 1.1 mm of a ring that stands under a ball of 10 mm.
- To read only the last move before. The gap can be many moves long.

**Limits:** The rise of a round corner is read upright, also for a cut that leans. The wide bands of law (c5) still read a column that this path passed as cleared whole. A finding of the new reading on a move with a rotary turn, a change of pose or a canned cycle is not read again against the solids: it stays, on the safe side. A leaning cutter clears a column by its flute length, as law (c4) reads it.

**Cost to change later:** one module, one function argument and one word in the stamp. No stored field and no file format changes.
