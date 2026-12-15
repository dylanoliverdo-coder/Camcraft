## #6327 - Playback on a work-turning rotary: the work turn is read from the segment's poses

**What was decided**

1. **The turn comes from the poses, not the frame's lerped axis.** On a
   work-turning rotary, `machine_view::play_turn(script, t)` finds the
   segment at `t`. It takes the turn that stands the segment's start pose
   upright and the turn that stands its end pose upright (`frame_turn` of
   each commanded pose). The frame's turn runs between those two. The
   lerp of the letters (`Frame::axis`) is no longer read for the turn.
2. **The short way, on the segment's rotary clock.** The turn moves from
   the start turn to the end turn by the shorter arc
   (`d` wrapped to `[-pi, pi)`). The fraction is `sim::leg_frac`, the
   same clock `Script::at` uses for the letters, so the work and the
   readout stay in step. A dwell or a tail holds the end turn. Before 0
   and past the end hold the first and last poses.
3. **One read for the whole frame.** The tool marker
   (`sim_marker_pose`), the tool body (`world::sim_tool_tris`) and the
   work-side elements (`work_turn::play_view`: part, stock, steel and,
   with #6296, the picks) all read `play_turn`. A frame cannot show the
   work at one turn and the tool at another.
4. **An unreachable pose is named.** When either pose of the segment has
   a part along the line, turning the work alone cannot reach it.
   `play_turn` returns `Unreachable`. The work is not turned, the tool
   keeps the old tip-relative draw, and the playback place ends with
   `· POSE NOT REACHABLE by turning the work`. No turn the machine
   cannot make is drawn as if it were the machine's motion.
5. **No work line, no change.** With no work-turning rotary (no rotary,
   or a head-tilting rotary), `play_turn` returns `None` and every draw
   is the same as before.
6. **Display only.** Nothing here writes the world or feeds a verdict.
   The gate's posed-steel laws are not touched.

**Why**

The machine turns A between two commanded poses. It never leaves the
turn's plane. The letters' lerp can leave it: canonical B flips
0 -> 180 as a pose passes under the line, so the lerped axis between two
poses square to the line can lean out of the plane. `frame_turn` then
had no answer, and the frame fell back to the tilted-tool draw (278 of
401 frames on the repro on main, 197 with #6281). Reading the two
commanded poses gives the turn the A-only machine actually makes, at
every frame.

**Dropped**

- Fix the letters' lerp so it stays in the plane: the lerp serves the
  readout and the other kinematics too, and the bad frames come from
  canonical letters that #5013/#6281 own. The display should not depend
  on which letters a pose was written with.
- Snap to the nearest reachable turn on a frame that falls back: it
  hides the bad frame instead of drawing the machine's motion, and it
  jumps at segment ends.
- Draw an unreachable pose as a turn anyway (best fit about the line):
  it shows a motion the machine cannot make. Naming it is the honest
  read.
- Interpolate the turn by straight time instead of the rotary clock: the
  work would lag the A shown in the readout on a move whose rotary leg
  arrives before its linear one (the rotary clock holds at 1.0 once
  arrived).
- One shared window walk for `seg_at` and `Script::at` (review NIT):
  it means a refactor of `Script::at` in `sim.rs` (1,519 lines, over
  the 400-line limit), which every sim consumer and the verdict paths
  read, in a display-only PR. Instead
  `seg_at_walks_the_windows_as_script_at_does` compares the two walks
  over t <= 0, t >= total, non-finite t, moves, a dwell, a zero-secs
  move and every window edge, so a drift on either side goes red.

**Cost to change later**

Small. `play_turn` is the one place the turn is decided; its callers only
match `Turned` / `Unreachable`. A different law (for example a
head-and-table machine) is a new arm there and a pin in
`machine_view_tests.rs`.
