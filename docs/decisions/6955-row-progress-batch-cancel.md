## #6955 - Browser row progress and Cancel; Regenerate batch cancel and progress

**Decided.**
- An operation row in the Browser shows the generation words of that
  operation in its state column: "42 %" when the generator announced a step
  count, "busy" when it did not, and "wait" while it waits in the queue. The
  words are short on purpose: the longer "Generating 42 %" cut the operation
  name to one letter at the 248 pt Browser width (seen in the screenshots).
  The Cancel glyph shows on hover or on the selected row. The kit reserves
  the slot of an action whether it is drawn or not, so a row in work gives up
  that width to its name. An idle row has no Cancel and keeps its width. To
  return the slot would need a kit change; this PR accepts the reserved slot. The operation page, the
  overlay and the Jobs tab keep their longer words. The row gets a Cancel
  action ("Cancel generation of <name>") while it is in work.
- Cancel of one row does what the Jobs tab does. A queued operation leaves the queue. The
  running operation stops at its next cancel point and the queue goes on.
  An operation of a Regenerate batch cancels the whole batch and keeps the
  single operations that wait behind it (the overlay Cancel still clears
  the queue, as before).
- A Regenerate stale / all batch has one cancel flag for the whole batch and
  one progress sink for each operation of the running round. Each parallel
  task installs both on its own thread (`RegenerateRound::finish_watched`).
  Cancel sets the flag. The batch is dropped, so no later round starts, and
  the batch writes no path and no history entry. A completed batch still
  lands as one undo unit.
- Batch progress shows the round, the count of finished operations and the
  elapsed time. A percentage shows only when the round has one operation and
  its generator announced a total (owner decision O3 of the #4444 plan).
- Cancel keeps no finished round (all-or-nothing, owner decision O4). A
  result that comes after Cancel has no listener.
- The Browser pass builds one snapshot of the generation words
  (`State::generation_rows`), not one read for each row. It builds nothing
  while no generation is in work. The snapshot is a map by operation name and
  reads the sinks of a round in hand, so its cost grows with the operations in
  work and not with rows times operations. The Cancel texts of a row are made
  only for a row in work. The pass is named `ui/browser_live_rows` for the
  frame-cost probe.

**Why.** Owner decisions O1, O3 and O4 of the #4444 plan (slices S3 and
S4): Regenerate All gets live progress and a real cancel, with no partial
batch. The existing API is used as it is (`generation_progress_of`,
`generation_word`, `generation_queued`, the cancel flag); no generator and no
path kernel changes.

**Dropped.**
- A cache of the row words keyed on the program: the readings change on each
  frame, so a cache has no useful key. One snapshot for each pass is the cost
  bound instead.
- A second Cancel flag for the program batch (`ProgramBatch`): the issue names
  Regenerate stale / all only. The program batch keeps its overlay text.
- A per-operation Cancel inside a batch: the batch is one undo unit, so
  stopping one operation would change what the batch writes (O4).
- Owner decision O5 (invalidate a landing result by input stamp, target
  identity, previous state and run ownership) is slice S2 of #4444, not this
  PR. This PR keeps the existing `still_current` check.

**Cost to change.** Small. The words are in `gen_worker/rows.rs`; the Cancel
action is in `browser_live.rs`; the batch handles are in `gen_batch/watch.rs`.
