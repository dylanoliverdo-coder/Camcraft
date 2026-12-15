## #6142 - Tormach measure-only probe DEBUG lines run only in the program run

- **What was decided:** In `assets/posts/tormach.cps` (`onProbeResult()`), each measure-only `(DEBUG, PROBE <axis> ERROR #19n <unit>)` line gets its own `o<n> if [#<_task> EQ 1]` / `o<n> endif` test. The set-WCS path does not change. The work is stacked on #6148 (#6140), which moves the same line.
- **Why:** The preview interpreter of the control reads the program too and probes nothing. It must print no deviation. The test is the pattern of the set-WCS path (#4521).
- **Considered and dropped:** One test that holds the `DEBUG` line and the tolerance test of an axis, with a nested `o` block: dropped, because the tolerance test already has its own `#<_task>` term. One test around all the `DEBUG` lines after the loop: dropped, because #6140 needs each line before the `M2` of its axis.
- **Cost to change later:** A few lines in `onProbeResult()` and their pins in `crates/post/tests/script_probe/probe_report.rs`.
