## #6383 - Threading: an insert as wide as the pitch shows at edit time

**Decided.**
- The Generate check `insert_width >= pitch - 2 * tolerance` in
  `thread_planned_in` is now the public predicate
  `camcraft_motion::turning::insert_fits_pitch`, with its text in
  `insert_pitch_refusal`. Generate calls both. The edit-time advice
  (`camcraft_app::operation::thread_insert_too_wide`, `thread_fit_advice`)
  calls the same predicate. There is one source of truth.
- The Pitch row of the Passes tab shows the state word "Insert too wide"
  while the page draft's pitch and the draft tool's width fail the predicate.
  No sentence is on the page.
- The reason is a row of the Issues card (level Review, fix "Choose tool",
  the shared key shape of #6295). It follows the committed operation. The
  row text is built only when its inputs change: the cache compares, in
  place, the tool's width and kind, the pitch and the tolerance (the row's
  text reads no more), never `doc_version`. The walk borrows each operation:
  a still frame builds nothing.
  Entries of a deleted operation are dropped on each collect. The cache
  lives in the owner of #6219 (`checks_cache`).
- Generate refuses the same pairs with the same text. No toolpath and no
  G-code changes. The one difference is for a NaN: the predicate answers
  "does not fit", where the old inline `>=` answered "fits". A NaN never
  reaches the door, because the finite checks above it refuse first.

**Why.** The user saw a thread op accepted in the editor and refused only at
Generate. The owner rules (#6176) allow a state word on the field and the
reason on the Issues card. Review level, not Failed: the op is not yet a
failed generation. The link is the existing Choose-tool fix.

**Dropped.**
- Putting the check in `tool_problem`: that law gates generation and the
  post, so the check would move a refusal to a new door.
- A sentence under the field: the owner rules forbid it.
- The edit revision (`doc_version`) as the key: `crates/ui/AGENTS.md` forbids it alone.
- The MCP edit reply: `MCP: none`. A follow-up may add the advice there, as
  the 2D Pocket's advice is.

**Cost to change.** Low. The predicate is one function. The row builder and
the word are two small call sites.
