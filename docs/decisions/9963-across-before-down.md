## #9963 - At a new work offset: across at the lift height, then down

**What was decided** (order of the coordinator,
https://github.com/NeoTech/Camcraft/issues/9963#issuecomment-8204599515):

- **The order.** At a change of the work offset, a post that lifts Z to a
  machine height writes the lift, then X/Y at that height, then Z. No block
  moves X, Y and Z together there. This holds with a new tool, with the same
  tool, and with no TOOL record.
- **The posts whose text changes:** Fanuc, Doosan DNM, Mazak, Mach4 and Haas;
  and, on a machine that states its safe Z, LinuxCNC, Tormach, Mach3, Grbl,
  grblHAL, FluidNC and TinyG. The Siemens 810M and the Centroid mill have this
  order since #9793.
- **`G43` that moves Z** (Fanuc, Doosan) waits until X/Y stand at the first
  point of the section.
- **The trigger is the offset word** (`G54` to `G55`). A program with one
  offset keeps each block, except on the 810M: an origin that changes inside
  one offset is a new frame there, and after a stop it can write one more
  `G0 G53 Z… D0` block (the safe side).
- **The lift is written again** when an operator stop or a tool change came
  after the first lift, because Z can have moved there. In Fanuc, Doosan,
  Mazak, and Haas with no stated safe Z, it comes after `T M6` and before
  `G43`; in Mach4 after the `G43 H` block, which has no Z word. The 810M
  writes it again after `M0` and `M1` in a new offset or origin, not after
  `T M6`. The Centroid writes it
  again after the stop of a setup change. On the Centroid, `M06` moves Z
  home first (the manual page that the post cites).
- **AI contour control waits for that `G43`** (Fanuc `aiContourControl`,
  Doosan `smoothing`): `G05.1 Q1` comes after the `G43` block, as it does
  inside one offset.
- **A first move with no stated start is refused** in Fanuc and Doosan: a
  feed, an arc or a probe move that is first in the new offset, in a section
  that does not state `StartX`, `StartY` and `StartZ`. The engine fills them
  with the end of the section before, a point of the old datum. The stream of
  the application states the start of each path (`post::dump`).
- **A post or a machine with no machine lift** keeps its text here. #10000
  refuses the change of offset there.

**Why.** The clearance height is a height of the new datum. When that datum is
lower, the old order brought the tool down over the first part before it went
across.

**What was considered and dropped.**

- To go across first after each tool change too: #1614 has a reason for its
  order inside one offset, and point 6 of the order keeps those blocks.
- To use a change of the origin or of the setup name in the same offset as a
  trigger: it changes the blocks of programs with one offset.

**Not covered.** In Haas, Fanuc and Doosan, a later section with no TOOL record
writes `G49` and no new `G43`. The application writes a TOOL record for each
operation. In the 810M post, an origin that a stream states after SECTION and
before the first move passes when Z is at the safe height.

**Cost to change later.** Small: `offsetSeen` and `xyFirst` in each post, and
the pins in `crates/post/tests/script_wcs/across_before_down.rs`. Not run on a
real control.
