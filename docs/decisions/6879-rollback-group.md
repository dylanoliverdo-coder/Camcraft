## #6879 - A refused write rolls its history group back

**What was decided:** `History` gained `rollback_group`: it inverts the
commands a group executed, drops them from the undo stack, clamps the open
frames, and restores the redo stack and the saved point as they were before
the group's first executed command. The group keeps that state lazily:
`execute` moves the redo stack into the innermost open group frame
(`GroupFrame::before`) only when the group runs its first command, at the
point where `execute` clears the redo stack anyway. Opening, committing or
cancelling a group never moves the live redo stack, so undo and redo inside
an open group (an AI chat turn, which closes with `cancel_group`) behave as
outside one. A closed inner group hands its kept state to the enclosing
group when that group ran no command of its own. A rollback of a group that
ran no command, only redos, undoes those steps as steps, so they stay
redoable. The MCP `post_under` runs its change through the history as one
group instead of raw `apply`/`invert` calls on the world. The two refused
grouped-write paths in the MCP program-entry tools call `rollback_group`
instead of `commit_group` + `undo`. A command that refuses its inverse
(`undo_refusal`) stops the rollback: the group closes as `cancel_group`
does, the commands stay on the undo stack as separate steps, and the
refusal is logged. A wrong inverse is never forced. The group methods moved
from `commands/mod.rs` to `commands/batch.rs`, so that `mod.rs` (over 400
lines on main) does not grow.

**Why:** A refused grouped edit folded its half-done commands and undid
them, which put the half group on the redo stack. MCP `redo` then
re-applied the first command without its after-action, and the old redo
entries were lost. `post_under` changed the world outside `commands/` with
raw `apply`/`invert` calls that are correct only when the inverse is
exact. The rollback leaves the document and both stacks as they were,
which the issue's Done means requires, and it keeps the post path inside
`commands/`. The first version took the redo stack aside at `begin_group`;
the review of head `001af79` showed that this hid the redo stack from an
MCP `redo` inside an AI turn and overwrote the redo entry of an MCP `undo`
in a cancelled turn. The lazy keep changes the redo stack only where an
executed command clears it in any case.

**Considered and dropped:** Taking the redo stack aside at `begin_group`
(the first version, see above). Building the second command before the
first runs is impossible: the suppressed command captures the entry state
after the action runs, and the after-action command needs the created
operation. A closure API (`try_scoped`) over the group was dropped because
the post path needs `&mut Env` inside the unit, and a closure over the
borrowed history cannot hold it. Cloning the redo stack is impossible:
history entries hold `Box<dyn Command>`, which is not `Clone`; the keep
moves the stack instead, and it costs nothing.

**Cost to change:** Callers that want the old fold-and-undo behavior can
still get it with `commit_group` + `undo`. The keep in `execute` is a
`mem::take` of a `Vec` at a group's first command only, so other group
users (AI chat turns, the hole pattern operation, the UI) pay nothing and
see the same stacks as before #6879. Removing `rollback_group` again would
break the three refusal paths that pin it.
