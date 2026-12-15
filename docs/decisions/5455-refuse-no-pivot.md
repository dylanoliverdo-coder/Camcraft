## #5455 - A rotary setup that states no WCS-from-pivot figure is refused by name

**Decided.** When the index-swing clause or its standing and tool-change
siblings judge a setup (a level rotary line turns the work), and that setup
states no `wcs_from_pivot`, the post is refused. The gate gives one problem
for each such setup, in program order, that starts with the name
`rotary pivot not stated` (`posting::swing_pivot::PIVOT_NOT_STATED`), names
the setup and says how to fix it: state the setup's `wcs_from_pivot`, or
`[0, 0, 0]` when the WCS origin is on the pivot. Before, the same setup
posted, with the name only on the gate report's not-judged line. The
refusal moves from the not-judged line to the problems; no data, no command
and no project version change.

**Why.** The Prime Directive: a swing judged about the WCS origin can read a
sweep that is too small (case 2 of the issue: the old reading passes a turn
that strikes the tool by 8.7 mm). A not-judged line lets that post out; a
refusal is visible and the fix is one figure per setup. This is the
recommended option of the ASK on the issue
(https://github.com/NeoTech/Camcraft/issues/5455#issuecomment-7604539857) and
the order of the maintainer session: refuse by name, as #3127 refuses a
rotary line off the WCS origin.

**Dropped.**
- Keep the not-judged line only (the state after #5464): a silent-looking
  pass of a sweep that can be wrong.
- Refuse only when the reading about the WCS origin would pass (a refusal
  that depends on the reading it doubts): it still needs the pivot to know,
  so it cannot be decided without the figure.
- Refuse one line per op: one per setup says the same with less noise, as
  the not-judged line did.
- The UI field for the figure: #5465. Until it lands, the figure is set by
  the `SetSetupWcsFromPivot` command, MCP or the project file.

**Cost to change later.** Small: the refusal is one function,
`posting_swing_pivot::not_stated`, called once from the verification gate.
Each rotary project that turns the work on a level line now needs the figure
one time for each setup before it posts.
