## #9518 - camcraft-sim check: a Z of a tool with the length compensation off

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **A new heading, `tool length`, names what the run does not know.** Each
  check reads a Z of the program as the place of the tip. That is true while
  the `G43 H<n>` of the called tool is active. Where it is not active, the
  control does not add the length of that tool, and the tip is not where the
  run reads it. The heading names such lines as NOT JUDGED, so the run does
  not end with exit code 0. The heading has no PASS line: the report of a
  correct program does not change.
- **NOT JUDGED, not FAIL.** With the compensation off, the result depends on
  the tool table of the control. With positive lengths from the gauge line,
  the tip is too low by the length of the tool. With lengths from the home
  position, it is too high. The run does not know which table the control
  has. `G43 H<n>` with another number than the T number is legal (RS-274/NGC:
  the H number does not have to be the number of the tool), and the run does
  not know what register n holds. No reading is sure, so no finding is a
  failure.
- **Which lines are named.** A line of a called tool is named when it has a Z
  word or when the Z slide moves, and its end is not a place that `G28`, `G30`
  or `G53` states. Those three state the gauge line, and they need no
  compensation (#9060). A move along X and Y states no Z. So the usual start
  of a tool (`G0 X.. Y..`, then `G43 H1 Z..`) is not named. `H0` is the
  register with no length: `G43 H0` is read as the compensation off.
- **The programs of the posts in `assets/posts` are not named.** The posts for
  a control with a tool table write `G43 H<n>` after each tool change, alone
  or with the first Z. The posts that write `G49` before a tool change
  (LinuxCNC, Centroid) then lift Z with `G28`, `G30` or `G53` only. The test
  `the_tool_change_layouts_of_the_posts_are_not_named` holds the four layouts.
- **One finding for each run of lines.** The lines of one tool with one
  compensation are one finding, from the first line to the last. A spindle
  word or a work offset between them starts no new finding. The report names
  the first 8 runs, and one more finding counts the others.
- **`--length-comp program|machine` states how the machine gets the tool
  length.** `program` is a control with a tool table: the program turns the
  compensation on. `machine` is a machine that sets the length with no word of
  the program: a tool setter, a sender that measures each tool, a tool change
  macro that applies the length (the LinuxCNC post has the option
  `writeToolLength` for such a machine), or a work Z that the operator sets
  with each tool. With `machine`, a Z with no `G43 H` is the place of the tip,
  as before this change, and a note says so. The H of another number is named
  with `machine` also.
- **The default is `machine` for the dialects `grblhal`, `tinyg` and
  `carvera`, and `program` for the others.** The posts of these three controls
  in `assets/posts` write no `G43 H`, and their comments give the reason: the
  control or its sender sets the length. A check of such a program must not
  end with NOT JUDGED for each tool. The note names the default and the flag.
- **The data is the reader's.** `ParsedSection::length_offset` has the H of the
  active `G43` for each section, and a new compensation starts a new section.
  `check` keeps it in `Section`. The G-code reader does not change. The check
  reads the program text for one thing only: whether the line of a move has a
  Z word.
- **The tests are in `tests/check/length_comp.rs`**, not in
  `tests/check/gauge.rs` as the issue proposed. `gauge.rs` has 386 of the 400
  lines that the file law permits.
- **Programs that passed before can end with NOT JUDGED now.** A program with
  no `G43 H` for a control with a tool table ended with exit code 0 before.
  That is the defect of the issue. A user whose machine needs no `G43 H`
  states `--length-comp machine`.

**Not done here:**

- **A read of such a Z at the gauge line**, so that the stock check finds the
  collision itself. The run needs two things for it that it does not have.
  The user must state that the tool table holds positive lengths from the
  gauge line. The reader must mark each move end whose Z was stated with the
  compensation off, as it marks the ends of `G53` (`machine_z`).
- **A T map word for the H of a tool**, for a shop that uses another H number
  than the T number on purpose. Until then such a program is NOT JUDGED on
  these lines.
- **A block that states only the Z that the tool has already.** The reader
  makes no move for a block that moves no axis, so the check has no line to
  name. A tool whose only Z words with the compensation off are of this kind
  is not named.
- **A `G49` block that moves Z.** Some controls move Z by the tool length on a
  `G49` block with no axis word. The run reads no move there.
- **`G43` with no H word**, where the tool in the spindle gives the register,
  is refused by the reader, as before.
