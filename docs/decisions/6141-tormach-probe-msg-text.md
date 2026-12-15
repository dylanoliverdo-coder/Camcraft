## #6141 - Tormach measure-only probe: the closing MSG names no parameter

**What was decided.** In `assets/posts/tormach.cps`, the closing stop of a
measure-only Probe operation (`set_wcs` none) now reads
`(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)` and then `M0`, the same text as
`linuxcnc.cps` writes (#6172). The DEBUG lines, the tolerance tests and the
set-WCS path are not changed.

**Why.** The LinuxCNC G-code reference (the base of PathPilot) says a
`(DEBUG, ...)` comment puts in parameter values and a `(MSG, ...)` comment shows
its text as written. The old text `(MSG, CHECK PROBE RESULT #190..)` showed the
literal `#190..` to the operator, who could read it as a value. Each value is
already on its own `(DEBUG, PROBE <axis> ERROR #19n <unit>)` line before the
stop.

**Considered and dropped.**
- Changing the MSG to a DEBUG comment that prints `#190`: a multi-axis result
  has more than one value, and the per-axis DEBUG lines already show each one.
- Changing the Fanuc-family `#3006` texts: a Fanuc `#3006` message is not a
  LinuxCNC MSG comment, and the issue names Tormach only.

**Cost to change later.** Low. No golden holds a Tormach measure-only probe
program. The pins are in `crates/post/tests/script_probe/probe_report.rs`
(`tormach_measure_only_msg_lines_name_no_parameter`) and the existing Tormach
probe tests. Not run on a real PathPilot control.
