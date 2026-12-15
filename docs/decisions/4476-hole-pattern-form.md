## #4476 - Quick ops: a hole-pattern form on the Stock page

**Decided:** the Stock page gets a "Hole pattern" group. It makes a Drill, Bore or Thread operation on the
stock from a point list, a line, a grid or a full or partial bolt-hole circle. A spot drill ahead of it is
optional. Both operations go in as one undo step. Both the form and the MCP tool `add_hole_pattern` go through
one app-layer door, `camcraft_app::hole_pattern_op::add`. That door holds the hole list, the stock heights, the
spot and main build, and the undo group, which moved there from `mcp/hole_pattern_tools.rs`.

**Sketch context:** the app has no separate Sketch context. There is no sketch page, sketch editor or sketch
context menu: `UiTarget` and `TreeMenuTarget` have no sketch entry. A profile appears only as a row of the
Stock page's "Profiles" group, so that row is the Sketch entry point. Its "Use circle centres" button fills the
form with the centres of the profile's circles and their one diameter. Circles of two diameters (beyond
`SAME_DIAMETER_MM`, 1e-6 mm) are refused by name, with both sizes in the document's units.

**Params patch through a callback, not a move of `patched`:** `add` takes an `apply` callback that sets the
field map on the seeded params.
- MCP passes its own `edit::patched`, which keeps the full free-form patch validation.
- The form passes `hole_pattern_op::apply_fields`, a whole-field replace. For the fixed map that the form sends
  (stock heights, `cycle`, `holes`), it gives the same params. A pin test compares the two field for field.
- Dropped: moving `patched` out of `mcp/`. It would carry about 440 lines of MCP-only checks with it
  (`nested_keys.rs`, which two other MCP tools also use). The app module never imports from `crate::mcp`.
- Cost to change later: if a future shared field needs a deep merge, `apply_fields` must learn it.

**Preview as text:** the form lists the hole count and the first 12 centres in the document's units. The list
is cached in the draft and computed again only when the pattern numbers or the units change. Dropped: a
viewport overlay of the centres. It needs a new draw-list layer and a frame-cost cache of its own; it can come
later over the same cached points.

**Direct execute, no new `CommandKind`:** the button runs the history group itself, as `panes/run.rs` and
`setup_orient_pick.rs` do. It does not queue a new `CommandKind` variant, because `state.rs` (4995 lines) must
not grow. The history marks the document changed, and `doc_version` is bumped.

**Read-only:** a read-only project (#3609) takes changes; only a save over the opened file is refused. The form
follows that rule like every other command.

**Refusals and warnings:** the status line shows refusals in plain words, never a JSON key. A setup with no
stock says to set the stock first. After an add, the status line names the operations and the hole count. It
also lists the holes off the stock and the same clearance or pocket-fit advice that MCP returns as its
`warning`.
