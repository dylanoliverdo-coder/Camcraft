## #6387 - the UI words of the edit states (slice 2)

**Decided.** The stale row of the Issues card reads `edit_state_of` and
says one message for each state. A path to regenerate says "Generate it
again to make the path current". An unresolved selection says "the
geometry that you chose is gone" and "Choose it again, then generate the
path again", and its fix button is the new `Fix::Reselect` ("Choose
geometry"), which opens the operation, as `Fix::Open` does. Both
messages add "Typed heights stay as set: Z .. mm" when the operation
has typed heights (`kept_overrides`). The row keeps its level (stale),
its reason and its facts. A current path has no row: a kept override
needs a cause to show, so it shows inside the stale row after a
re-pick, a stock edit or a tool change. The words and the state are
built once for each input change, in the cache of the stale reason
(`StaleWords`). The words are in `issues_card/edit_words.rs`.

**Why.** The state comes from the verdict that the post gate reads, so
the words cannot say "current" or "regenerate" where the gate says
otherwise. A tool problem still reads before them: `OperationState`
answers `Blocked` first, so a deleted or unfit tool keeps its own row
and its "Choose tool" fix (slice 1 named this). A regenerate button on
a lost selection would only fail again, so that state gets its own fix.

**Dropped.**
- A "check to rerun" message. The app has no fact for it: the rest
  digest is part of the one path stamp, so an upstream change reads
  `Regenerate`. A separate verification stamp is safety-floor work
  (`stamp.rs`, `posting.rs`). The issue stays open for it, so this PR
  is `Refs`.
- The name of each kept height ("Face depth"). `kept_overrides` returns
  the typed `Height` values only; a name for each field needs a typed
  list in the app. The row says the Z value.
- A new row for a kept override on a current path: it would add a row
  to each operation with a typed height.
- A re-seeded Slot or Probe value (slice 1 note): not heights, not read.

**Cost to change.** Low. The words are strings in one file; the state is
derived on each read.
