## #7153 - a PathPilot thread-mill row imports with the pitch not set

**Decided:** a PathPilot table imports its thread-mill rows as thread
mills with the pitch not set, and the whole table is not refused. The
PathPilot format has no pitch column. Four places carry the change:

- `Tool::why_not_sane_with_the_pitch_unknown` (new): holds the pitch
  rules of a thread mill whose pitch is not set; the form angle still
  refuses first, a mill that states a pitch is still checked in full,
  and every other rule runs.
- The PathPilot parser and the import command call that check. The
  Hurco and CamTools readers keep `why_not_sane`: their formats can
  state a pitch, so a 0 pitch there stays malformed.
- `Tool::why_not_sane_for_project_load` holds a thread mill whose
  pitch is 0: a saved project loads the mill as held ("Correct it
  before generating or posting"), not corrupt.
- `resolve_pitch` refuses a mill whose pitch is not set, by name and
  for both forms: the operation asks for the pitch on the tool. Before,
  a multi-form mill with no pitch resolved to the silent 0.0 value.

`Tool::why_not_sane` itself is unchanged, so the verbatim pre-#1186
oracle sweep in `tool_sanity_tests.rs` stays byte-identical, and the
tool commands (a user states a pitch) stay strict.

**Why:** the PathPilot `.csv` format has no pitch column, and the
`tool_table.rs` doc already says the required threading pitch stays
unknown until the controller tool table supplies it. Issue #7153
expects the row to import as a thread mill with the pitch not set, and
the operation that uses it asks for the pitch. The generic sanity
checks already accept a 0.0 pitch (they need a finite, non-negative
value), so the pitch rule is a thread-mill rule that this one format
cannot supply.

**Dropped:** skipping the thread-mill row and importing the others. It
loses the tool, and the PathPilot import has no `skipped` channel. It is
the issue's second choice only. Also dropped: making up a default
pitch. A 0.0 pitch is a silent wrong answer, and any other guess is a
wrong pitch.

**Cost to change later:** small. If a future PathPilot table has a
pitch column, `locate_columns` can read it, and the parser calls plain
`why_not_sane` again.