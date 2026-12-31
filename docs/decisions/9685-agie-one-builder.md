## #9685 - AGIE: the hold, verify and the post build the same job files

**What was decided.** `camcraft_post::agie::AgieWork` is one job as the application
hands it over. Its `check` builds the text of each controller file and writes
nothing. Its `export` builds the same text with the same code and writes it.
`posting::agie::checked` calls `check`, and the hold of the Post dialog, `verify`
and the post run `checked`. So the three refuse in the same words.

**Why.** The refusals of the code that builds the files came in the post alone. The
CCB035 quality of a die (the issue) was one of many. A copy of each rule in
`checked` would be a second list, and a new rule of a writer would be missing there.

| Refusal of an export that needs no controller file | Where it is judged now |
|---|---|
| A quality that is not for this shape or this thickness | `check` |
| Stock: top not at Z0, thickness, working span, margin to the contour | `check` |
| The start hole: missing, outside the stock, too near to the contour, off the axis of a circle | `check` |
| The contour: not finite, too many points, collapsed, crossing, not convex where it must be, corners too near, arcs that are not exact | `check` |
| An open cutoff: edge, air tails, approach, travel | `check` |
| A group: count, sides, one stock, a clear band between the works | `check` |
| The job name, and the names of the files of a group | The post only. The "not run" line (`AGIE_NOT_RUN`) names it |
| The destination | The post only: it is not known before |
| The separation cut length | The export. PR #9688 (#8945) adds it to `checked` |

- The hold does not know the job name. The refusal of a group named its works by
  that name (`PAIR201`). It names them as the job file does now: `CUT1`, `CUT2`.
- A bad job with a wrong separation cut length names the job first. It named the
  separation first before. The post writes nothing in the two cases.

**Dropped.** A dry run of the full export into a temporary folder: the hold must
write nothing.

**Cost to change later.** Small: `crates/post/src/agie/work.rs` and one call.
