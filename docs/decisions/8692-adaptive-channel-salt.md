## #8692 - A saved Offset rings path of a planner kind reads Stale once

**Decided.** A scoped stamp salt, `crates/app/src/operation/stamp_8692.rs`
(one call line in `stamp.rs`'s `stamp_full`), covers the operation forms
that reach the adaptive planner whose channel check #8625 re-budgeted:
`Adaptive2D` under the `Spiral` method without rest machining, and
`Pocket3D`, `MultiAxisRough` and `RotaryOffset` under the `Adaptive`
strategy, `Pocket3D` not with the shell on. A cache a project saved
before the salt reads `OpStatus::Stale` once, the post refuses it
("inputs moved since generation"), and it clears when the op is
generated again. The salt byte is `adaptive-channel-budget-8692`.

**Why.** #8625 (merge a5c1f8efdb, commit af0606225b) changed the channel
check to the average half-width of the pocket
(`machining2d/adaptive/budget.rs` `channel_half_width`, `grow.rs` the
`chan_clear`/`LEAST_WORK_MAX` refusal): a level the old budget refused, so
`pocket_hsm` fell back to Offset rings, can now get the adaptive plan.
The stamp had no term for that choice and #8625 neither bumped
`GENERATOR_OUTPUT_VERSION` nor wrote a salt, so a saved rings path
digests exactly the same today and reads `Ok` - the program posts a path
that is not what the generator makes now. The #3704 law wants the record
true: a cache that is not the current output reads `Stale`. The choice
depends on the geometry and the carried stock, so no input subset bounds
where it moves: the salt covers the forms (the #8137 pattern). The
strategy gate is a code fact, not a guess: `machining3d/hsm.rs`'s
`plan_level` returns the ring level for any strategy that is not
`Adaptive` before it calls `adaptive_passes_with_feeds` - those caches
cannot change, so they keep their stamp. A 2D Pocket is not in the set:
#1517 retired its `Adaptive` strategy (the create and edit doors refuse
the combination, and `pocket_adaptive_migrate` opens a document saved
before v69 as `2D Adaptive (Spiral)` without rest, which the salt
covers).

**Considered and dropped.**

- `GENERATOR_OUTPUT_VERSION` 8 -> 9: too broad. It stales every saved
  cache of every kind, and #8625 changed only the adaptive channel
  budget. The #8181 precedent for a planner-choice change is a scoped
  salt (`planner-v2-8181`), and `stamp_ring_feed.rs` is the precedent
  for scoping a 3D-family salt by strategy.
- A record only, the old path stays current: the issue records the
  saved rings path is not unsafe, but `Ok` says the cache is what the
  generator posts today, and it is not. A record would leave the false
  `Ok` in place.
- Salting the 3D kinds whole, without the strategy gate: it would stale
  caches whose levels never call the planner (`OffsetRings` strategy),
  for no output change, and blur the line `stamp_ring_feed.rs` already
  draws.
- A 2D Pocket under the `Adaptive` strategy in the set: #1517 retired
  the combination - the create and edit doors refuse it
  (`POCKET_ADAPTIVE_RETIRED`), generate refuses it, and a document saved
  before v69 migrates to `2D Adaptive (Spiral)` on load
  (`pocket_adaptive_migrate`), which the salt covers. The arm
  could never fire on a document, and the create door refuses the
  operation a pin would have to make.
- The wide salt of the pre-read (every `Adaptive2D` and every strategy
  level): the Trochoidal method, rest machining and a Pocket3D shell
  level never call the re-budgeted planner - they plan with
  `adaptive_troch`, `rest_adaptive_previous` and the shell rings - so
  the wide salt staled their caches for one regeneration with no output
  change. Chosen instead: the narrowed salt, for the same reason the
  strategy gate drops the 3D non-Adaptive levels. The test matrix pins
  the Trochoidal form, the rest form and the shell form as kept.
  Forms the operation parameters cannot name, or that the pre-read did
  not verify, stay salted on the safe side: `Adaptive2D` under the V2
  planner engine (`planner.engine()` is not a parameter), a Pocket3D
  carried-rest level (the carried stock, not a parameter) and a
  Pocket3D `rest_rough` level (its rings route was not verified in the
  pre-read).

**Cost.** One regeneration of each saved cache of 2D Adaptive (Spiral,
without rest) and of the three kinds under the `Adaptive` strategy (a
Pocket3D shell level keeps its cache), once after this merges. Adding
a kind later is one match arm in `applies`; the test matrix names the
kinds, their strategies and the forms kept.

**Saved examples.** The shipped stamp this salt covers is renewed in
this PR (the #9581 pattern, commit `aa6bf2c5ff`): a scan of all 29
`.camproj` files under `examples/` with the app's own loader and
`current_stamp` finds exactly one operation the salt covers -
`Adaptive rough` of `examples/catalog/2d/adaptive-pocket/adaptive-pocket.camproj`.
Its stamp moves from the digest without this salt
(`13878055125008772688`) to the digest with it (`15669048363305547306`,
the value the app's own generation stores); nothing else in the file
changes, the saved moves stay, and the operation regenerates with the
same moves and the same findings (13222 moves, the same path
signature `6281394115400926053`). No test pins the old value. The
other eleven stale readings among the shipped projects are kinds this
salt does not cover and predate this branch (identical files and
digest code on `main`); they are left as they are - renewing a cache
whose current output is unknown would show an old path as current -
and `posted_feed` skips them (not `Ok`). The train check of #9786
failed on `2D Adaptive` alone, the one shipped path of that kind this
renewal restores.
