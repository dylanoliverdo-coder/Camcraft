## #7041 - a Haas probe guard of no length is not written

- **Chosen:** `onProbeGuard` in `assets/posts/haas.cps` writes no `G31` when
  no axis moves, and a note says why (`PROTECTED PROBE MOVE OF NO LENGTH -
  NOT WRITTEN`). The same early return covers the default `probeSkipAlarm`
  `position` and the `mcode` form. A guard that moves keeps its skip and
  its check on each moving axis. This is the rule already used for Fanuc,
  Doosan and Sinumerik (#6755, #6763).
- **Dropped:** Writing the skip and then a check of a still axis. A move of
  no length has nothing to protect, and a check of an axis that did not
  move is not the defect the issue names.
- **Cost to change later:** Restore the unconditional `G31` in
  `onProbeGuard`, and drop the Haas case of
  `probe_guard_no_length::haas_guard_that_moves_no_axis_writes_no_g31`.
