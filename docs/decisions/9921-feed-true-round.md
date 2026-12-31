## #9921 - The shank and the holder on a feed read the true round of a bar that lies

**What was decided.** The laws of the shank and the holder on a feed (c, c4, c5) take
the top of a declared round that lies on its side from the round, not from its mesh of
32 sides. They use the bar of #9335 (`RoundBar`).

- An uncut column stands at the true top of the bar. The mesh is lower there: 0.24 mm
  at 100 mm diameter, 0.72 mm at 300 mm.
- The re-read by the solids (#5448, #5695) has the round beside the mesh. So a band is
  clear where it is over the bar beside its crest, and it is held where it is in it.
  A side plane beside an upright round has the same two reads.
- A column that the program ahead did not cut stands at the round. "Not cut" is: not
  under the round that is inside of the mesh.
- The change is in a small module of the verifier, `verify/true_top.rs`. The top that
  the other laws read does not change. For an operation on the stock, a higher top there
  would hold rapids that are clear, because no re-read by the solids runs for them.

**Stamp salt.** A stored path on such a bar reads Stale one time. The post does not
calculate these laws again, so a stored clean verdict would post. The salt has no height
test, by the order on the issue: a path with its shank over the bar reads Stale one time
too, which is the safe side. It holds for a Trace and an Engrave that the laws read
against the stock (#9814, #9822) too. A box, an upright round and a stock from a model
keep their stamp.

**More strict than necessary, in two cases.**

- A cut ahead that takes less than the mesh error (0.72 mm at 300 mm) counts as no cut.
- A finding on a wall of the part is not read again by the solids, so it takes the one
  top of the bar at each point.

**A part in the bar.** The audit of #9831 found the same gap for a Trace and an Engrave of the
top face of a part, on the setup's own bar and on a bar taken uncut. The one reading above
closes it, with no code for these kinds. The rows are in `lying_round_feed_9921`.

**Dropped.**

- A finer mesh for each round stock: it changes the simulation and each stored stamp
  (#9400 has the same decision).
- The outline of the stock. At its widest line the bar is up to 0.72 mm wider than its
  mesh. This change does not read a shank there.
- The copies of a pattern folder (`feed_there`) and the neck of an undercut cutter (law
  g). They read the mesh as before. They have their own solids and grids, and the issue
  does not list them.
