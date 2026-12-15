## #6525 - A Tormach or LinuxCNC probe stops its spindle before the G53 Z lift

**What was decided.** A touch-probe section (a stated speed of 0) on the
Tormach (`assets/posts/tormach.cps`) and LinuxCNC
(`assets/posts/linuxcnc.cps`) mill posts writes its `M5` (#574) right
after `T<n> M6`. When the probe is already loaded and the post writes no
tool change, the `M5` comes before `G43 H<n>`. In both cases it comes
before the Z lift that follows the length offset (#1596: `G53 G0 Z..` on
Tormach; on LinuxCNC `G53 G0 Z..` or `G91 G28/G30 Z0` by its retract
choice). Before, the `M5` came after that lift,
so the section's first axis move ran before its stated stop.

The spindle-stop pin (`script_probe/probe_spindle_stop.rs`) no longer
skips `G53` blocks: the first block with an axis word after the tool
change is the first move, whatever its frame. It now also checks the
LinuxCNC post, and a new case checks a second probe section that keeps
the tool.

**Why.** #574 says that a probe states its spindle stopped before its
first move, whatever the tool change did. The `G53` lift is an axis move.
PathPilot's `M6` stops the spindle, but a same-tool section writes no
`M6`, and the program must not depend on the control for the stop. The
LinuxCNC post has the same preamble (PathPilot runs on LinuxCNC), so it
had the same order and gets the same fix.

**Dropped.**
- Keeping the `G53` exception in the pin. A lift straight up is the
  least dangerous move, but it is still a move before the stated stop.
- Moving the lift after the `M5` at the end of the preamble. The lift
  must stay right after `G43` (#1596: before any X/Y move), and a cutting
  section writes its `S.. M3` after the lift.

**Not changed.** The part-in-spindle station preamble (Tormach, #4486)
already writes `M5` before its `M0`, `G43` and lift. The Mach3 post writes
no probe `M5` in its preamble and is not in the pin's post list; that is
a separate question, not part of this change.

**Cost.** One more conditional block in each preamble. The probe goldens
of Tormach (seven app goldens and one recorded golden) move one line.
