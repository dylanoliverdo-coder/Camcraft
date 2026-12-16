## #6892 - Session API, slice 1: the app `Session` and the history revision

**What was decided.**

- This PR is the first slice of WP13 (#6875). It does not meet the full
  "Done means" of #6892. The remainder has its own follow-up issue.
- `History` gets a content revision (`commands::Revision`). Each value is
  unique in the process: it comes from one global counter, and it never
  comes back after an undo or a load. Two documents never share a value.
- The revision moves on `execute`, on an `undo` or `redo` that changed
  something, on a committed (folded) group, on a group rollback, and on
  `clear` (a new or a loaded document).
- The revision does not move on `mark_clean`, on a path or a disk stamp
  change, on an open or cancelled group that folds nothing, or on a world
  write that does not go through the history (an ephemeral command such
  as the selection).
- A new `crates/app/src/session.rs` has `Session`. It owns the world, the
  history, the path and the disk stamp. Its revision is the history's
  revision. The world is private: only `replace` (a load) and `reset` (a
  new document) put in a different world, and both clear the history, so
  the revision moves. `history_mut` is safe, because each change of the
  history moves the revision. `check(seen)` refuses a result made for a
  different revision with `StaleRevision` (Prime Directive: a stale
  result never lands silently).
- The live MCP host of the UI (`crates/ui/src/mcp_host.rs`) reads the
  revision: it bumps `doc_version` when a tool ran or when the revision
  moved. This only adds refresh cases. It removes none.
- To keep `commands/mod.rs` (454 lines, over the 400-line rule) from
  growing, the read-only accessors of `History` moved without a change to
  the new `commands/history_read.rs`, next to `Revision`.

**Why.**

- The full "Done means" changes the MCP `Env` (about 675 `env.world` and
  189 `env.history` sites in about 100 files) and the UI `State` (about
  3,600 `state.world` / `state.history` sites, `state.rs` at 4,934 lines).
  A `Deref` from `Env` or `State` to `Session` does not work for the common
  form `x.history.execute(&x.world, ..)`: the two borrows go through one
  `deref_mut` and one `deref` of the same value, which the borrow checker
  refuses. So that change is a large mechanical diff that touches many
  open PRs. It goes in its own PR, on this API.
- A unique revision value makes a cache key safe: a key of the old
  document, or of an undone state, never matches again.

**Considered and dropped.**

- A per-history counter that starts at 0: two documents share values, so a
  cache of the old document could match the new one. Dropped.
- A revision that moves on `mark_clean` too: each save would refresh every
  cache. The saved state is read with `is_dirty`, not with the revision.
- Skip the model-group compare of the live MCP host when the revision did
  not move: a world write outside the history can still change the groups.
  Kept the compare as it is.

**Cost to change later.** Low. `Revision` is a small value type. A move of
the rule (for example a bump on `mark_clean`) is one line in `History`.
