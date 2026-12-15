## #6320 - The Fanuc mill post turns G43 on in a rapid with its Z word

**What was decided.** At each tool change the Fanuc mill post
(`assets/posts/fanuc.cps`) writes `G00 G43 H<n> Z<clearance>` in one
block, right after `T<n> M6`, before the spindle start. The height is the
section's ClearancePlane, else its RetractPlane: the height that the first
X/Y traverse already used (#1633). The first traverse then does not
write that height again. It writes its own Z-only rapid when its height
differs (a first rapid above the clearance) or when Z has left the G43
height. Z has left it after any later block that can move: a motion
code, an incremental or machine-frame block, a Z word (a probe retreat, a
cycle, the retract before the next section), and after a G43.4 arm. The
post checks this in one place (`spendG43` in `block()`), not in each
writer. A tool change in a section that states neither plane is refused
by name: no program carries a bare `G43 H<n>`, with or without a later
X/Y traverse. This is option 1 of the issue.

The G43 block moves Z, so it is the section's first move. A touch probe
(a stated speed of 0) therefore writes its `M5` (#574) between `T<n> M6`
and the G43 block, not after it (#6510 review). A probe section with no
tool change writes no G43 block and keeps its `M5` where it was. The
spindle-stop pin (`script_probe/probe_spindle_stop.rs`) looks for the
first axis word from the tool-change block on, so a G43 block with its
Z word counts as that move.

**Why.** G43 adds the H value to the end point of its own block. If the
block has no axis word, a control with parameter 5006 bit 6 (TOS) = 0
moves Z by the offset value, and the program does not state that move.
With TOS = 1 the control shifts the coordinate system and does not move
Z. (0i-F Operator's Manual for Machining Center B-64604EN-2/01, PDF
p. 142 and p. 147; FANUC America D74F-0210-PB11, PDF p. 159.) When the
Z word is in the G43 block, the tool goes straight to the compensated
clearance height on both settings. The post states no move that the
program does not show. This does not depend on the TOS value of the
machine, and no manual gives its factory value.

**Dropped.**
- Option 2 of the issue: a machine-file field for TOS, with the bare
  block only where the field says 1. It adds a field and a refusal for
  each machine that does not state it, and the one-block form is safe on
  both values.
- Putting the G43 block after the spindle start, at the first traverse.
  The issue asks for G43 H Z and then the X/Y positioning. A later block
  also leaves more lines between the tool change and the offset, so more
  output (probe and cycle paths) would have to keep the height state.

**Not changed.** The Haas, Mazak, Doosan DNM, Mach3 and Mach4 posts write
their own bare `G43 H<n>` after `T.. M6`. None of them uses the Fanuc
output, so they are follow-ups and not part of this change. The
`camcraft-gcode` read-back reads the new block as a rapid to the
clearance height. A G43 block below the clearance still fails the
`clearance` rule at the X/Y traverse after it (pinned in
`readback/clearance.rs`).

**Follow-ups named, not changed.** The G43.4 arm (`G43.4 H<n>`) also
has no axis word; with the same H already on through G43 the offset does
not change, so no move is expected, but it is the same class. A
hand-written stream whose later section has no TOOL record runs under the
preamble's G49 with no new G43 (the generator writes TOOL for every
section).

**Cost to change.** Low: `lengthOffsetOn`, `spendG43` and the height
check in `xyFirst` in `fanuc.cps`. The goldens show each change.
