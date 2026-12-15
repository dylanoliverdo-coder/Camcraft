## #5942 - A Deburr path with skipped edge stretches is marked incomplete

**What was decided**

- `cl::Toolpath` has a new field `skipped: u32`: the count of edge
  stretches that the generator skipped as out of reach. More than 0 means
  that the path is correct, but not complete.
- The Multi-Axis Deburr sets it to the stretches with no clear pose (no
  pose inside the max tilt, the rotary plane or the cone's flank, plus the
  stretches that the shank, holder, cone, bottom window or entry/exit
  sweep blocks). The 3D Deburr sets it to the edges that climb steeper
  than the cone's flank.
- Exclusions for topology or size are not counted: inconsistent winding,
  more than two facets on an edge, degenerate faces and wedge angles
  outside the break size's range. These edges are not a reach limit of
  the tool, and their notes stay as before. The edge filters and the
  programmed window are not counted either: they are the user's choice.
- The project file saves the count as the additive key `skipped` of the
  path (absent is 0). A file from before #5942 loads as a complete path.
  The path transforms (frame, rigid map, rotary wrap, copies, stitch,
  finish clip, WCS yaw) keep the count; a join adds the two counts.
- `OpStatus` and `status_of` do not change. MCP and the scripts (the
  `generate` answer, `get_job`, `cam.verify()`, so the CLI too) show
  `"status": "incomplete"` and `"skipped": <n>` for a current path with a
  count above 0. Each other row is as before, without the `skipped` key.
- The UI has a new state word `Incomplete` ("Incomplete: N edge stretches
  skipped"). It comes after "Post refused" and before "Review". The
  Browser row shows "incomplete" with the warning badge; the folded
  Browser chip counts it; the Issues card lists it as a row to review.
- The mark does not block the post, and `cam.verify()` does not count it
  as a failure. The cut that the path makes is correct; the setting
  `Unreachable edges: Refuse` is the way to block (the issue's
  recommendation).

**Why**

- The Prime Directive asks for a visible "incomplete" mark for an
  operation that is computed only in part. A note alone is not visible
  enough: a user who does not read the notes sees `ok`.
- About 15 callers compare `OpStatus::Ok` (the post gate, the verify
  freshness gate, the simulation). A new `OpStatus` variant would change
  each of these gates without a review of each one. A count on the path
  gives the mark and leaves the gates as they are.

**Considered and dropped**

- A new `OpStatus::Incomplete` variant: it silently flips the posting,
  verify and simulation gates.
- Parsing the notes for the count: text is not a contract.
- Blocking the post for an incomplete path: `Refuse` already does that
  for a user who wants it.
- Counting the topology and size exclusions: they are not reach limits,
  and the issue names the reach skips.

**Cost of change**

- Low. To block the post later, read `skipped_of` in the post gate. To
  count other skips, set `skipped` in that generator. A new `OpStatus`
  variant later needs the review of each `OpStatus::Ok` caller.

**Merge of `main` (2026-12-09)**

- `main` added three readers of the state word after this branch. The
  Browser row tone (`row_tone`) gives `Incomplete` the tone `Warn`, as
  `Review`: the path is current and posts, so it is not the `Refused`
  tone of a failed or refused operation. The Jobs tab (`standing_of`)
  lists no standing row for it, and a landed job of an incomplete path
  ends as `Generated` (`job_end` already did so): the Jobs tab lists
  failed and refused runs only, and the Issues card keeps the incomplete
  row. The band keeps its sub line with the count; `main`'s "See Issues"
  link stays for refused and blocked operations only.
- Dropped: the `Refused` tone and a Jobs row for an incomplete path; both
  would show a posting path as a failed run.
- The Multi-Axis Deburr count reads `main`'s `Unreached::total()` (no pose
  plus blocked), the same sum as before.
