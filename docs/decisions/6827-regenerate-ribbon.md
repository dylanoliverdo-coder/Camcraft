## #6827 - Regenerate toolpaths from the ribbon

**Decided.** Start `Regenerate all` immediately. Show progress and Cancel
in the Issues card, as for `Regenerate stale`.

**Why.** The user can stop a long job even when the program has few
operations. The number of operations alone gives no reliable time estimate.

**Dropped.** A confirmation dialog for large programs would need a threshold.
Users would still need Cancel during the job.

**Cost to change.** Add a prompt before the ribbon starts the batch and
test both answers. The worker can keep its progress and cancel controls.

### MCP

**Decided.** Track `MCP: Regenerate all` separately. Make regeneration of
current operations an explicit choice for a whole program.

**Why.** The synchronous `generate` handler and the background request
parser must accept the same choice. See `crates/app/src/mcp/tools.rs`
(`generate`) and `crates/app/src/mcp/background.rs` (`generate_call`).

**Dropped.** Changing the meaning of `generate` without arguments would
make existing scripts rebuild current operations.

**Cost to change.** Update both paths and their tests together. Regenerate
the tool reference and update the guide.

### Currency of a program batch

**Decided.** `ProgramBatch::still_current` checks every landed round, in
landing order, before it applies that round to the check. It compares what
the round read when staged: the operation, its failure record and the stamp
of its inputs. The round in flight gets the same check. A missing
operation is stale. The check inverts only the applied, verified part, so
the world is the same after the call.

**Why.** A deleted operation with incomplete inputs read as current. An
earlier failure record could be written over a newer state. Changed inputs
of an earlier round passed. One uniform check closes all three.

**Dropped.** Checking only the round in flight (the old way). A flag on the
operation entity (a second source of truth). Treating delete then undo as
stale: undo restores the same operation, so the write is safe.

**Cost to change.** The `Seen` snapshot in `regenerate_program.rs` is the
one place to widen or narrow what counts as the same world.

### Regenerate all goes through the actions layer

**Decided.** The ribbon, the menu and the status bar queue
`CommandKind::RegenerateAll` or `CommandKind::RegenerateProgram` through
`crate::actions`. Nothing runs mid-frame.

**Why.** The single entry rule of `actions.rs`. A queued command also
retires an old refusal banner and cannot change the document after the
frame counts were read.

**Dropped.** Calling `State::regenerate_program` from the pane.

**Cost to change.** One match arm in `State::run_action`.
