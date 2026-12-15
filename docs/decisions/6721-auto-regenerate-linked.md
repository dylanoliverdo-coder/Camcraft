## #6721 - Regenerate toolpaths when a linked model changes (opt-in)

**What was decided.**

- A per-user preference, **Regenerate toolpaths when a linked model
  changes**, is in `ViewPrefs` (`prefs.json` key `regenerateLinkedModels`).
  It is written only when on. An absent key reads as off, and an older
  build ignores the key. The row is on the Settings window's **Tools and
  import** page. **Restore page defaults** turns it off. It is not a
  document setting and is not on the undo history (#877).
- With the preference off, the link check works as before, byte for byte:
  the file is imported at the first check that sees it change, and the
  operations only go Stale.
- With the preference on:
  - A changed file is imported only when the next check (one interval
    later) finds the same size and time. A CAD program that writes one save
    in several steps gives one import and one regeneration.
  - The link check marks the import that it queues (`LinkWatch::queued`,
    the path and the model). The mark is taken when the next import lands
    or is dropped (Cancel, another document). So a manual import is never
    taken for the link's import, and no inference from the status or the
    path alone is needed.
  - As that import lands, the operations that are Stale before the update
    are noted. After the update, the batch of **Regenerate all stale** runs
    with those operations spared (`RegenerateBatch::sparing`,
    `RegenerateAll::sparing`). A spared operation is never staged and is
    not named as skipped. An operation that goes Stale in a round (a later
    operation whose program ahead moved) is still regenerated, as in
    **Regenerate all stale**.
  - Skip on fail, the rounds and the one undo unit do not change. A failed
    operation keeps its old path and its Stale tag, and the status line
    names it.
  - The update and the regeneration are two undo steps. One undo takes back
    the regeneration, and a second undo takes back the model change.
  - While a generation or a regeneration batch runs, the link check imports
    nothing. The running batch ends whole, and then the change is imported
    and regenerated. The regeneration starts as the update lands, unless a
    generation runs (the user can start one while a STEP file imports);
    then it waits. An undo of the update (or another update of the model)
    before it starts drops it, and the operations stay Stale for the user,
    as with the preference off. Turning the preference off also drops it.
  - The status line says "<model>: its file changed - imported again,
    regenerating its Stale operations", then the result of the batch
    (regenerated N, and skipped by name). The lead gives no count: a round
    can add an operation, so only the result counts.
  - Cancel of the import, an import worker that stops without a result,
    and a new or opened document clear both the import mark and a waiting
    regeneration. The revision compare alone is not identity: a model of
    the same name and revision in another document must not match.
  - Known limits, kept on purpose:
    - A linked STEP file that states no length unit asks for one at the
      re-import. That import is then the user's, after the answer, and it
      does not regenerate.
    - The spared list is taken as the update lands. An operation that the
      user edits while the regeneration waits for a running generation is
      not in it, and is regenerated too.
    - A spared operation is left Stale. An operation after it whose program
      ahead reads it is regenerated against its old path, as a manual
      Generate of that operation would be.
  - Nothing is posted or saved. The MCP and the CLI do not change: the
    preference belongs to the window, and an agent already has
    `regenerate_all`.

**Why.** The main use is SolidCraft and CamCraft side by side: a saved
change in the CAD program updates the toolpaths with no click. Sparing the
operations that were already Stale keeps a cause that the user has not
acted on (a deleted tool, an edited stock) for the user, as the issue asks.
The spared list is the clean seam: it does not change any safety rule of
`RegenerateAll`. The settle check and the wait for a running batch keep the
history at one update and one regeneration for each settled save, and they
never cancel a batch halfway.

**Dropped.**

- A live link to a running SolidCraft (a socket or an MCP push). The file
  check needs nothing from SolidCraft beyond its save. A push can come
  later and use the same regeneration step.
- Posting after the regeneration. A post is the user's step after review.
- Regenerating every Stale operation (plain **Regenerate all stale**). This
  would also run operations that are Stale for another cause.
- An include list (only the operations that the update made Stale). An
  operation that goes Stale in a round, behind a regenerated operation,
  would then stay Stale and be named at the cap. The spared list keeps the
  rounds of **Regenerate all stale**.
- The settle check with the preference off. It would change today's
  timing for everyone.

**Cost to change later.** Low. The preference is one key. The spared list
is an addition to `RegenerateBatch` that a caller can leave empty.
