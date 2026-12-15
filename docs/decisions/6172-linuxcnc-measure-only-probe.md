## #6172 - LinuxCNC measure-only probe: the deviation shows before its stop

**What was decided.** In `assets/posts/linuxcnc.cps`, a Probe operation that
writes no work offset (`set_wcs` none) now writes, for each probed axis:

1. the deviation `#19n`,
2. `o<n> if [#<_task> EQ 1]`, `(DEBUG, PROBE <axis> ERROR #19n <unit>)`,
   `o<n> endif`,
3. the tolerance test and its `M2`, as before.

The closing stop of a measure-only result reads
`(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)` and then `M0`. The set-WCS
path (G10 L20) is not changed: its O numbers, its guard and its text stay the
same, because the new O number is taken only on the measure-only path.

**Why.** The LinuxCNC G-code reference says a `(DEBUG, ...)` comment puts in
parameter values and a `(MSG, ...)` comment shows its text as written. Before
this change the `M2` of an out-of-tolerance axis came before that axis's
DEBUG line, so the operator never saw the value that stopped the program. The
DEBUG line had no `#<_task>` test, so the UI preview (`#<_task>` = 0) printed a
value that was not probed. The MSG line showed the literal text `#190..`.
This is the same fault set as #6140, #6141 and #6142 on the Tormach post.

**Considered and dropped.**
- One `#<_task>` block that holds the DEBUG line and the tolerance test
  nested inside it: it gives the same result with one O number less, but a
  nested O block is harder to read on the control, and the flat form matches
  the existing guard of the set-WCS path.
- Changing the out-of-tolerance MSG text (as open PR #6148 does for Tormach):
  the issue does not ask for it, and the text has no `#` parameter.

**Cost to change later.** Low. No golden holds a LinuxCNC probe program. The
pins are in `crates/post/tests/script_probe/probe_g10_l20.rs` (text, and runs
in the test LinuxCNC model with negative controls). Not run on a real
LinuxCNC control.
