## #6182 - The feed pass sweeps the tip that the level fit reads

**Decided.** `optimize_feed` lowers its sim with `Stock::subtract_tip` and the corner radius of
`Pocket3DParams` (`links.approach.tool_corner`), as the rest leg does since #4967. A corner of 0
is the flat call, so a flat end keeps its feed words byte for byte.

**Why.** A flat sweep takes the cusps and the round floor corner that a ball or a bull nose
leaves. The next engagement read then sees less material than the tool meets.

**Effect.** The law scales each bite by `median / engagement`, so the change can go either way.
On the pin's round pocket (8 mm tool, 4 mm stepover, two levels, 922 planar cuts):

- Ball nose: the flat sweep slowed 4 cuts to 333 mm/min of 500. The tip sweep reads the cusps in
  every ring, the median load rises to the first ring's load, and no cut is slowed.
- Bull nose (2 mm corner): the flat sweep slowed 4 cuts; the tip sweep slows 68 (to 455 or
  357 mm/min). 72 feed words change.

No feed is above the programmed feed or below `FFO_FLOOR`, as before.

**Dropped.** A separate engagement read at the tip's height: the chord reads the material above
the tip, as before.

**Cost to change.** Small: one call in `optimize_feed`. This supersedes the line "`optimize_feed`
... still read a flat end" of the #4967 entry.
