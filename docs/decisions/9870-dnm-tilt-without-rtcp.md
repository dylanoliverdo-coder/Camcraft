## #9870 - The Doosan DNM post refuses a tilt on a control with no tool tip control

On a machine whose file states `controller.rtcp: false`, the post turned
the table to the angle of the operation and wrote X Y Z of the part that is
not turned. It wrote no G43.4. The tool cut in the wrong place, and the
program had no finding.

**Decided** (by `sarge-coordinator`, issuecomment-8188277661).

- Without RTCP, an A or a B that turns is refused by name (the half turn of
  an A table arrives as A0 B180). The message has the
  operation, the angle and the reason. No A word is written.
- The refusal comes before the check of the brake codes. Else a user states
  the codes first, and the program is refused all the same.
- An upright section posts as before, with its explicit A0.
- With `rtcp` true, or not stated on a machine that tilts, nothing changes:
  the section is under G43.4.
- The pins of the sign of the indexed A word (#4513, #3541) and of its feed
  (#885) become pins of the refusal. That word is not written any more.

**The other posts.** One MCP test asks each shipped mill post for the same
job on a control without RTCP. LinuxCNC, Grbl 1.1, FluidNC, grblHAL, Haas
and Tormach PathPilot turn the positions. Each other one refuses by name.
Only the Doosan DNM post had the fault.

**Dropped.**

- *Write the positions of the turned part.* It is the better end state for a
  user of such a machine. It needs the rotary line, the travel checks and
  the first-traverse law of the posts that do it. It is a feature with its
  own issue, if somebody needs it.
- *Remove the declaration `toolTipControl`.* The post still writes G43.4 on
  each control that has it, and the declaration counts only there.

**Cost to change.** Small. The refusal is one block in `tilt()`.
