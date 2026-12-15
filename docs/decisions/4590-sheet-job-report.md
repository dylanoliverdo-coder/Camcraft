## #4590 - 2D sheet job report: pierces, lengths, cycle time, CSV / HTML / JSON

**What was decided**

- **Where the code lives.** The report model, the pierce law and the three
  writers are in `camcraft-cl` (`cl::sheet_report`,
  `cl::sheet_report_write`): they work only on toolpaths and plain values.
  `crates/app/src/sheet_report.rs` reads the document (the setup's
  operations in program order, their cached paths, the sheet job record or
  the stock box, the material) and fills the model. No new edge between our
  crates: `app` already uses `cl`, and `cl` already uses `geometry` (for
  `NestReport`).
- **The pierce law.** A path with a plasma record counts its torch spans
  (the program's own statement of each torch on). Any other path counts
  each cutting move (feed, plunge or arc) that follows a rapid or starts the
  path. A waterjet or laser contour is then one pierce; a gap crossed at
  rapid is a re-pierce; a router entry is one plunge after a rapid, and
  depth passes inside the cut add none.
  - Dropped: "a rapid that descends to the cut plane" (the waterjet tests'
    own reading). It needs the cut plane height, and it misses a path that
    starts in the cut. On the recorded goldens both readings give the same
    count, and the cl tests pin that.
- **The time law** is the tool list's (`tool_list::tally`, now
  `pub(crate)`): each move's length over its feed, rapids at
  `RAPID_MM_S`, plus the cycle dwells. No tool change time: a sheet job
  report is about the cut, and the tool list keeps its own change
  allowance.
- **The pierce delay** is the operation's own: a plasma path's recorded
  `DELAY` wins over the operation field; a waterjet adds its abrasive
  delay to its pierce time; a laser uses its pierce time; other kinds
  state none. The generators do not yet write waterjet and laser dwell
  records (they say so in a path note), so the report takes the operation
  fields. The HTML page and the MCP description say that the times are
  estimates.
- **The sheet** is the setup's sheet job record (`set_sheet_job`) when it
  has one, else the world box of the setup's stock. The material is the
  stock's own, else the document's, else "not stated".
- **No nest yet.** The document holds no nest (#2160 is open), so the nest
  section (sheets, material use, requested and placed parts) is absent
  (`null` in JSON). `NestSummary::of(&NestReport)` is ready and tested, so
  the nest work only has to pass its report in.
- **Formats.** CSV: a "Field,Value" block, a blank line, the operations
  table with a total row, then the parts table with a nest; CRLF line
  ends (RFC 4180). JSON: one object with the keys `setup`, `sheet`,
  `nest`, `operations`, `totals` in that order. HTML: one page, inline
  style, no script and no outside file. All three are deterministic: no
  time stamp, fixed decimals (0.001 mm, 0.1 s, 0.01 %).
- **Surfaces.** MCP `get_sheet_report {setup?, format?}`: JSON as the
  structured result, CSV or HTML as `{format, text}`. GUI: an "Export job
  report…" row in the setup's Tool list page, Export group, next to
  "Export tool list…"; the file extension picks the format. Both are pure
  reads: no command, no history step.
  - Dropped: a row on the Setup post page or in the menu bar. The menu
    bar is being changed by the SolidCraft kit series (#4245); the Tool
    list page already holds the setup's paperwork exports.
- **Wire EDM operations are left out**, as in the tool list (they mount no
  tool and are not sheet cuts).
- **Suppressed operations are left out**, as the post leaves them out
  (#110): a report must not state pierces and time for a cut the program
  does not make (review audit of PR #5075).
- **A stale path is marked, not hidden.** A path generated before the
  operation's last edit is still counted, as the tool list counts it (an
  estimate), but its row reads `stale` (CSV/HTML Generated cell, JSON
  `"stale": true`) and the summary names it under "Stale paths": its
  numbers are the old path's while its pierce delay is the current
  parameters'. Generating again clears the mark.

**Cost to change later:** small. The writers are three functions over
one struct. A nest, a per-part row or a consumable cost is a new field and
a new block in each writer. When the generators write dwell records, the
plasma rule (the record wins) extends to them.
