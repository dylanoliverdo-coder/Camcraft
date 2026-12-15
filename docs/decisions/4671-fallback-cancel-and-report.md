## #4671 - The constrained-mesher fallback: cancellable and reported (#3511, #3512)

**Decided.** The constrained-mesher fallback of the machining mesh (#3444)
moves to `crates/kernel/src/mesh_fallback.rs`.

- It runs `solidcore_tess::mesh` on a worker thread with an 8 MiB stack. The
  worker has its own copy of the record.
- The caller polls its `CancelToken` every 20 ms while it waits. On a cancel
  it returns `MeshRefusal::TimedOut("the constrained mesher")` at once. The
  worker finishes inside the mesher's own bounds and its plan is dropped:
  nothing it makes after the cancel is used.
- A run that a cancel abandoned still counts. A process-wide count of
  live runs (`mesh_fallback::constrained_mesher_runs()`) lets one run at
  most be alive, as #5955 lets one import worker at most run. The next
  fallback waits until the live run ends, and polls its own token while it
  waits: a cancel there is its own
  `TimedOut("waiting for an earlier constrained-mesher run")`, so the user
  and the tests can tell the wait from the run.
- If the thread cannot start, the mesher runs on the caller's thread as
  before, still in its turn. That run cannot be cancelled, and a warning
  is logged.
- When the fallback replaces the display plan, the mesh adds one note for
  each capped face, and the same text goes to the log at info level.
- A fallback that fails returns the new `MeshRefusal::FallbackFailed`. It
  keeps the face, the sag and the tolerance of the first capped face, and
  the mesher's reason.

**Why.** The pinned solidcore-tess (`fa67b3f`) has no cancel hook in
`mesh`. The upstream head (`74a23617cf`, 2026-11-26) has none either. A
token in the mesher is a change in another repository plus a new pin. A
time or triangle bound would also need a watchdog, because nothing inside
the mesher can be polled. Stopping the wait is the smallest change that
gives the user a clean cancel now, and it keeps the rule that a partial
plan is never handed out. `FallbackFailed` is a new variant, not
`FaceCapped`: in `camcraft_geometry::step`, a `FaceCapped` refusal can make
the importer try a coarser chord for a file with edge gaps (#2976). A
failed fallback must not newly take that path, because the acceptance
checks must not change (#3511 "Not in scope").

**Dropped.**
- A cancel token in solidcore-tess. That is the right end state, but it
  needs work upstream: the follow-up is #6587.
- Refusing a fallback while an abandoned run is alive, in place of the
  wait. The user's next import would fail for a run that ends on its own
  soon; the wait gives the same bound on runs and keeps the import.
- A time or triangle bound with its own refusal. It also needs a thread,
  and a fixed bound can refuse a slow model that would have meshed.
- Returning the original `FaceCapped` when the fallback fails. It hides the
  mesher's reason and triggers the edge-gap loosening.
- Giving `FallbackFailed` the face-bound advice in
  `camcraft_geometry::step::refusal`. The refusal text already names the
  face and the sag, and changing the advice is wording work in another
  crate.

**Cost.**
- After a cancel, the abandoned worker uses one core, plus the mesher's own
  rayon threads and a copy of the record, until the mesher's bounds end it.
  On the #3444 plate that is about 1.2 s in debug; on a large model it is
  much longer.
- Because of the one-run rule, an import after a Cancel that needs the
  fallback waits for the abandoned run to end. An import that does not
  need the fallback does not wait. #6587 removes this cost.
- Each fallback copies the record once.
- If solidcore-tess gains a token (#6587), `run` passes it to the mesher
  and drops the thread, the wait, its stage and the count. `STAGE` and
  `FallbackFailed` stay as they are.
