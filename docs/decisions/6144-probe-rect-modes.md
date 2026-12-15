## #6144 - Probe operation: rectangular boss and pocket modes (centre and size in X and Y)

**What was decided.**

- Two new modes, `RectBoss` (a boss or a web) and `RectPocket` (a pocket
  or a slot). They are appended at the end of `ProbeMode`, because the op
  digest hashes the mode ordinal and the older modes must keep their
  digest.
- One new parameter `size: [X, Y]` (mm, the nominal full size). A size
  of 0 skips its axis, so a web or a slot is probed in one axis. Both 0,
  a negative size, or a pocket with no room for the ball and its
  back-off on a probed axis are refused by name. One function
  (`probing::rect_refusal`) holds the rule. The command doors (create,
  edit, and the tool door for paste, retype and re-tool) call it with the
  ball diameter of the mounted probe, and generation calls it again. When
  the tool does not resolve or is not a touch probe, the door judges the
  pocket room against the back-off alone (no ball) and the tool door
  names the tool problem. The UI mode switch edits a draft, and only
  Apply sends the edit command, so the door does not block the switch.
  The digest covers `size` only in the rectangular
  modes. The project file writes `size` only when it is not `[0, 0]`
  (a size kept after a switch to another mode stays in the file, so a
  switch back keeps it). An older file loads with `[0, 0]`.
- The touches follow the round modes. A rectangular boss is touched
  inward, with a rise to the safe plane between touches, as the Boss
  mode is. A rectangular pocket is entered once at its centre and touched
  outward, as the Bore mode is. The centre comes from the existing mean
  of opposite trips (`found_axes`). No new centre logic was written.
- The size goes through the post stream as the `SIZE` record of #6143
  (`found_sizes`, `FoundRec.sizes`, the `Sizes` property of
  `onProbeResult`). That record gives a size to each axis that exactly
  two opposite measuring touches travel along, which is what a rectangle
  probed in X and Y (or in one axis) makes. The post side has no
  rectangle-specific code. The size error is `(trip high - trip low) -
  span`; the ball diameter is in both the trip distance and `span`, so it
  cancels out, and a positive value is a larger feature.
- On Tormach the rectangle's size errors are reported as #6143 reports a
  bore's or a boss's diameter error: in the `#19n` after the deviations
  (`#192` X and `#193` Y when both axes are probed, `#191` for a
  one-axis web or slot), on a `(DEBUG, PROBE <axis> DIA ERROR ...)` line.
  They are reported only: no tolerance test, no offset write. The other
  probing posts set or check the centre only, as they do for a bore.

**Why.** The issue asks for the centre error and the size error in X and
Y, and allows one axis only. The posts already average opposite trips
for the centre, so a 4-touch rectangle needed no new centre code. #6143
merged first with a size record for any pair of opposite touches; a
rectangle makes such pairs, so one size record serves the round and the
rectangular modes, and every post that reads it reports both.

**Considered and dropped.**

- A size record of this PR's own (`SIZE hi lo span` inside each `AXIS`,
  a separate `onProbeSize` hook that refused the rectangle on each post
  without it, and a tolerance stop on the size): dropped when #6143
  merged its own record, so the stream has one size form and one hook.
- Reuse `radius` and `inset` for the two sizes: this gives no new
  field, but it gives two meanings to one word, and the UI and MCP would
  show the wrong names.
- Refuse a degenerate rectangle at generate time only: the review of
  `16af2ff0b` showed that the command doors then accepted it into a
  committed operation, against the rule to validate when the command is
  created.
- A second copy of the size and room checks in `is_sane`: it would give
  two rules that can drift, and `is_sane` gives no name.
- An `Edge`-only approach-distance law: there is none in the code. The
  stylus laws (`stylus_hits`, `stylus_reach_hits`, `search_advisory`)
  judge each move of each mode, so the rectangle touches get the same
  limits as the Edge touches without a mode branch.

**Cost to change later.** A tolerance on the size, or a `SIZE ERROR`
label in place of `DIA ERROR` for a rectangle, is a change to #6143's
record and to `tormach.cps`, shared by the round modes. Another post
reports sizes when its `onProbeResult` reads `Sizes`.
