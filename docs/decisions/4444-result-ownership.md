## #4444 - slice S2: result ownership and stale-input checks

Date: 2026-12-14. Taken by `worker · qsmits` for slice S2 of the reviewed plan of #4444.
It follows the owner answer O5: a running generation is stale after a change of the input
stamp, the target identity, the previous state or the run ownership. A selection or
presentation change does not make it stale.

### Decided

- `GenerateOperation::still_current` (`crates/app/src/commands/operation/generate.rs`) also
  checks two more things:
  - The entity found by the name is the entity that staged. A deleted and re-created
    operation is a new target.
  - `operation::op_stamp` of the live operation equals the stamp that the run staged with.
    So an edit of the stock, the tool, the geometry or a predecessor makes a late success
    stale, also when the operation record does not change. The stamp check runs last,
    because it is the one check that reads more than this operation.
- The staged stamp is `next_operation.stamp` (the stamp that the success writes). No new
  stamp field.
- A refusal of a staged run carries its target: `GenRead::Staged { stamp, entity }`
  (`StagedGeneration::read`). `record_refusal` writes no failure record when the entity is
  not the live one. `GenRead::At` stays for the `record_refusal` arm and a UI test helper; after
  this PR no production caller passes it.
  `RecordGenerationFailure::still_current` also checks the entity.
- The UI worker (`crates/ui/src/gen_worker.rs`) and the MCP background lane
  (`crates/app/src/mcp/background.rs`) use `StagedGeneration::read`. The UI keeps no private
  copy of the read type.
- An Undo of a Delete is a new target. `DeleteOperation::invert` spawns a new entity with the
  same operation, cache and failure. A single run or a Regenerate All round that was out
  during the Delete and its Undo is discarded with the named message ("the operation changed
  while it generated"), and a late refusal writes no failure record. On main such a result
  landed, because all values were equal. This is a visible change, and it is safe: the user
  generates again.
- Run ownership in the UI: a new request for the operation that runs now retires the running
  run. Its cancel flag is set and its receiver is dropped, so it lands nothing. This is also
  true when an edit and its undo put the values back to those that the run read
  (`GenJobs::supersede`, `crates/ui/src/gen_worker/land.rs`). The Jobs tab gets a Cancelled
  end for the retired run, as for `abandon`. The MCP lane already had a ticket for each run.
- Left for slice S3: the retired thread runs to its next cancel point while the new run
  starts, so repeated requests can leave several draining threads. The plan keeps the
  resource reservation of a cancelled worker until it exits; that is S3's work.
- `RegenerateBatch::still_current` (`crates/app/src/commands/operation/regenerate.rs`) checks
  each landed round against the world that the round was staged in: the earlier rounds
  applied, not the parts of the same round. Then it applies that round. Before, it applied
  the earlier parts one at a time. That was correct for the value check. But with the stamp
  check, a part whose stamp reads a part of its own round (a carried stock) would have made
  the batch stale.

### Why

The plan (section (e), "Stale results") found that the success path compared the operation
record, the cache and the failure by name only. The failure path compared the stamp but not
the entity. The exact-undo value contract stays: an edit and its undo make a staged result
current again (`a_result_is_stale_after_an_edit_a_generation_or_a_delete`,
`late_success_after_a_stock_edit_is_discarded`).

### Dropped

- A document identity field. A document change already calls `GenJobs::abandon`, which
  drops the receiver. A re-created entity has a new id, so the entity check also covers a
  different document.
- A stable operation id that survives a Delete and its Undo, so that a run out during them
  could still land. Dropped: it needs a new schema field and a project file change, and the
  only gain is to keep one result that the user can generate again.
- Cancel of the old run only when the inputs changed. The plan pin asks that the later
  request owns the result also when the values return to A.
- A stamp check in `RegenerateBatch::next_round`. The round is staged from the world, so its
  stamp is correct by construction.

### Cost to change

Low. The checks are in four functions, with one field (`starts`) on `RegenerateBatch`. The
stamp check adds one `op_stamp` call for each landed result and for each part at each round
check. It runs at landing, not in a frame.
