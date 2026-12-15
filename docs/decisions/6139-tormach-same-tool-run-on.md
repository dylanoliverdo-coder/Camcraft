## #6139 - Tormach post: the same tool runs on between two operations

**Decided.** `tormach.cps` holds the `M9` / `M5` of a section end. The next
section's start writes them, unless that section runs on. A section runs on
when all of these are true:

- the same tool, already loaded by this program (#1626), with no stop since;
- a stated spindle speed, the same rpm and the same direction;
- the same work offset and the same setup name;
- no part-in-spindle station (#4486) on either side.

A section that runs on writes no `M5`, no belt note, no `S M3` and no
`G53 G0 Z0`. It keeps the coolant when the coolant code is the same, and
writes `M9` (with `M210` for `M207`) and the new code when it is different.
Its first traverse is the `G0 Z<clearance>` of #1614, before X Y.

An after-operation stop (`M0` / `M1`), a setup change and the program end
write the held `M9` / `M5` at the place where they were before.

**Why.** The script has no lookahead: `onSectionEnd` runs before the next
section's `PARAM` and `TOOL` records. A held stop that the next
`startPreamble` writes or drops keeps the change in the one post file. The
written stop comes first in `startPreamble`, before the sequence-number
force and the operation note. Thus each case that does not run on posts the
same text as before.

**A 4th-axis index between two sections that run on.** The index keeps its
own `G53 G0 Z0`, then `G0 A..` (#3100), with the spindle on. The old output
also had the spindle on at the index: its `S M3` came before the index
lift. Thus the change adds no new move with the spindle on. It only removes
the `M5` / `S M3` pair and one `G53 G0 Z0` before it.

**Dropped.**

- A whole-stream lookahead global in the Rust engine (as `programOffsets`).
  It changes the shared engine for one post.
- A run-on with a new work offset or a new setup. The clearance height of
  the new section is relative to a different zero, and the operator can
  expect a stop there. These keep the old output.
- A run-on with no `TOOL` record or no `PARAM SpindleSpeed` for the second
  section. The old output is kept; no state is guessed.

**Cost to change.** One post file and its tests
(`crates/post/tests/script_dialects/tormach_same_tool_spindle.rs`).
