## #6990 - red main: an Undo of a Delete and a staged Regenerate All round

Date: 2026-12-14. Taken by `maint-fix-6990` while fixing the red post-merge gate.

### Decided

- The test `a_deleted_staged_path_operation_makes_the_batch_stale` now expects the batch to
  stay stale after the Undo of a Delete. #6980 decided that the restored operation is a new
  target (`docs/decisions/4444-result-ownership.md`). No product code changes.

### Why

The test still expected the value-only rule from before #6980. The stricter rule discards a
result that the user can generate again.

### Dropped

- A change of `RegenerateBatch::still_current` so that the old round lands again. It would
  weaken the target identity check.

### Cost to change

Low: one assertion in one test.
