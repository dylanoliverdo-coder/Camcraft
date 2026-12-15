# 6934: undo after a Models click in an open operation

Chosen: the Models click stays a selection. Selection is not on the undo
timeline (`History::execute_ephemeral`). A one-step selection memory, kept
only while an operation is open, lets the next Undo restore the old
selection first. History is not touched, so a second Undo still undoes the
real step.

Dropped: making the click a history step (it would put selection on the
timeline for every click); making Undo skip the operation step (it would
skip a real step); a status line only (does not stop the deletion).

Notes: a second Models click replaces the memory, so one Undo reverts only
the last click. Redo does not re-apply a selection undo: the click was never a
history step, so Ctrl+Z then Ctrl+Y does not round-trip a selection. The
memory is dropped when another operation is open, when the selection is no
longer the one that the click set, or when a history step came after it.
