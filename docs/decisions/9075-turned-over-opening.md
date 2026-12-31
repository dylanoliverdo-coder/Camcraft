## #9075 - A holder in the air of a turned-over opening reads the opening as stock

**What was decided.** `Held::into_tops` (crates/app/src/stock_sim_held.rs) gives the
Carried arm `b.display()` instead of the raw `b.dex`. The rest grid now reads a column
the program cut through as air, the same reading the viewer path
(`verdict_with_credits`, stock_sim_held.rs:328) and `Body::display`
(crates/sim/src/stock_sim/carry.rs:370) already made.

A cut-through is not a flag: the engine keeps it as `top < floor`, both finite
(carried_read.rs). `Body::carry` swaps top and floor on a flip
(`top[j] = tz - f; floor[j] = tz - t`, carry.rs:347-353), so a column cut through in
the first setup has its old underside as a finite standing top after the turn, with a
floor above it. `empty_at` (carry.rs:259) reads that column air (`t < f`), and
`display` sets its top to `NEG_INFINITY` when the floor is judged. The raw tops kept
the finite height, so the laws that read the rest grid saw a full column and refused
a holder standing in the air of the opening: "shank/holder at move N collides with
the uncut stock".

- A right holder in the air of the opening goes. Where the program can not prove the
  opening, the refusal stays: an unjudged floor keeps the raw reading (`display`
  returns the raw dex when `!floor_judged`), and a column with material standing
  (a partial cut, e.g. a 5 mm floor left under the opening) keeps its top, because
  `empty_at` is false for it. The boundary is strict - `empty_at` reads a column
  air only for `top < floor` - so an opening cut to exactly `Z = 0.0` without
  breaking through keeps `top == floor` and stays conservatively refused as stock
  (probe of the second rework head: `bottom = -0.001` reads air, `bottom = 0.0`
  holds `ShankHit`).
- Staleness through a scoped salt, `crates/app/src/operation/stamp_9075.rs`:
  the #3704 law gives a bump **or** a scoped salt ("generator output changes bump
  the version or write a scoped salt so affected caches read Stale and cannot
  post before regeneration", stamp.rs). The salt
  `turned-over-opening-reads-air-9075` is written into the digest of exactly the
  operations whose reading this fix moves. The salt reads the turns that the
  stock really takes, not the turns between neighbour setups: the block of the
  operation's setup - back to the last new block, crossing the carries and the
  same-hold clips that hand the block and its judged floor across - and salts
  when the composed turn of any two setups of the block flips.
  `Body::display` differs from the raw tops only when the floor is judged, and
  a floor is judged only by a turn (`floor_judged || turn.flips()`, carry.rs).
  The stock passes a setup that states no stock of its own in one carry
  (`stock_sim_route::carries_past`, #8770), so a flipping turn can stand between
  two setups that are no neighbours; the rule can salt too much (a false Stale,
  one re-read), never too little: a same-hold own-stock clip behind such a turn
  keeps the judged floor and is salted (its `standing_stock` reading changed
  too, though the setup declares its own stock); an unturned or Z-rotated
  carried setup, a side-on carried setup (the re-read clears the judged floor,
  and a side-on turn never flips), and a new block after a turn keep their
  stamps on their own turns; a flipping pair that runs to them from an
  earlier setup of their block salts them too. A setup behind a side-on
  re-read can salt although its own neighbour step does not flip - a false
  Stale, one re-read; that is the sanctioned
  direction of the rule. An operation of the first setup, of a setup with its
  own stock, or of a document without setups keeps its stamp bit-for-bit (the
  implicit-setup law; #8206 refuses a setup that is not in the document). Every
  salted operation reads Stale once and cannot post before regeneration. A
  cache saved with the false `ShankHit` warning reads Ok today because a verify
  warning does not move the stamp; the salt is what moves it.

**The rework, on the coordinator's decision.** The first head of this PR
(coor ORDER, seq 221723, 2026-12-29: "no version bump, a stamp salt with its
own module (only the operations that it reaches), examples and goldens back
to main") replaced the version-bump path the first head carried:
`GENERATOR_OUTPUT_VERSION` 8 -> 9, the re-recording of the nine test
constants that digest the version (`waterjet_profile`, `wire_stamp`,
`deburr_cache_stamp`, `machine/laser_lead_plan`, `thread_entry`,
`rotary_flow_lead`, `contour_auto_level` + `floor_stock`,
`contour_dxf_sketch/open_chain_side_compat`) and the renewal of 75 stamp
lines of the 29 shipped example projects. That head passed the full
verification (SUITE_EXIT=0, quick gate 65 steps, 0 failed, 0 stalled). The
reworked head puts the examples and the constants back to their base values
and carries the scoped salt instead.

No shipped example carries stock from an earlier setup (no `examples/**`
declares `FromPrevious`), so the scoped salt moves no shipped stamp line:
the example projects stand at main's values and no golden moves. Root
first-part Pocket1 + Drill1 and guide-3d 3D Finish1 stay Stale by design,
exactly as on main, and the shipped `.nc` files keep encoding main's
regeneration sequence (the reading recorded during the first head's
verification: `examples/first-part.nc` line 60 `G00 X-46.49 Y-26.54 Z45.`
is the regeneration lead-in, and lines 312-330 post `G73 ... F115.` against
the cache feed of 300).

**The second rework, on the review of the first** (review 6546570483,
2026-12-29). Three blockers, all closed in this head: the salt's scope moved from
`uses_carried_stock` to the setup-entry walk (above, and the dropped bullet
below); the coordinator's safety pins stand in `slot_stack_9000.rs` (the holder in
the solid wall beside the turned-over opening, the side-on unjudged floor) and in
`stamp_9075.rs` (the unturned and Z-rotated carries, the side-on carry, the
same-hold clip behind a turn, the new block after a turn, a setup outside the
document); and the reader table below was re-read against live code, correcting
rows 2, 3, 7 and 8 and recording the two carried-body readers that keep the raw
tops.

**The third rework, on the review of the second** (review 6554298653,
2026-12-30). One blocker and two should-fixes, all closed in this head. The
blocker: the salt walk went from neighbour to neighbour and stopped at the first
re-read carry, but the stock does not. A setup that states no stock of its own
is passed by the stock in one carry (`stock_sim_route::carries_past`, #8770),
and the flipping turn then stands between setups that are no neighbours. Measured
on a project with Setup1 (cut), Setup2 `[90,0,0]` empty, Setup3 `[180,0,0]`: a
`Probe work offset` in Setup4, of its own stock and the same hold as Setup3,
stayed `Ok` touching Z 30 in the air of the opening, with the same stamp before
and after the PR - a cache saved before the PR keeps the unsafe `Ok` and nothing
tells the user that its height is in air. The fix is the rule above: the salt
reads the composed turn of any two setups of the block, which can salt too much,
never too little. Two pins stand for the row, in `stamp_9075.rs`:
`an_empty_side_on_setup_does_not_hide_the_turn_across_it` (the carried setup
behind the empty side-on setup) and
`an_empty_side_on_setup_does_not_hide_the_turn_from_a_clip_behind_it` (the
own-stock setup behind it). The two should-fixes: the caller table below gained
the tenth caller (row 10), and the PR body now names the present scope and the
present head. The review also notes that `stamp_9351.rs` has the same
neighbour-between-setups walk, untested; it can need its own issue, and it is
outside this PR's scope.

**The lesson of the dropped re-stamp path (kept as a record).** The first
head's re-stamp wrote fresh-load live digests - what `operation::op_stamp`
computes on a freshly loaded document ("the old value is the digest without
the salt", `2d19e5477f`). A first probe pass regenerated every operation in
memory before reading the stamps, and its values went red in the full
verification: `first_part_posts_the_shipped_program` and
`ramp_limit::stating_changing_or_clearing_a_limit_marks_the_operation_stale`
(SUITE_EXIT=101, 2 of 65 gate steps). The program-ahead rest term digests
each predecessor's *cached path signature*: `Ahead` (rest/ahead.rs) holds no
stamp field, and a regeneration pass rewrites the predecessors' caches, so
every operation regenerated after a drifted predecessor inherits a rest term
computed from moves that were never saved. The fresh-load pass - no
regeneration, one pass, no fixed point to chase, a stamp line never entering
a live digest - was the correct target. The machinery is dropped with the
version bump; the lesson stands for any future re-stamp.

**What the fix clears, and what it does not** (the pinning test's readings,
crates/app/tests/drill_prior/slot_stack_9000.rs):

- The false refusal's family is the carried-grid readings: `FluteShort { at: 12,
  depth_mm: 20.0 }` and `ShankHit` at moves 17, 18, 22 and 23. On the turned-over
  row before the fix they stand (the baseline reading with the committed assertion,
  `9075-measure-A.log`); after the fix the suite is green
  (`gate-logs/test-20261229-055029`): the turned-over row carries neither, and the
  upright row never carried them (a column whose raw top sits below the block is
  not stock to the laws on either reading).
- `Gouge` (moves 2, 3, 7, 8, 12, 13, 17, 18, 22, 23) and `RapidInPart` (moves 4, 6,
  9, 11, 14, 16, 19, 21, 24) are part-mesh readings of the fixture: its part cube
  is never cut, so the slot runs inside the part on every row, on every turn. The
  pre-fix upright reading (`9075-measure-B.log`) carries exactly the same two lists
  as the post-fix one: the fix changes no finding they name. They are not this
  issue's, and the pin does not touch them.

**Every reader of the changed grid** (the ten production callers of `into_tops`),
with what changes for it. The table was re-read against live code for the second
rework head: rows 2, 3, 7 and 8 are `Held::Plain`-only calls the fix does not
move (the review of the first rework head reported them as changed). Row 10 came
in with the third rework head: #9900 added it, and it reached this branch when
main merged in.

1. `rest.rs:311` `PriorPlan::sweep_batch` - the "program ahead" grid the laws read,
   and the Carried arm's `into_tops` the fix moves. Cut-through columns read air
   now instead of a finite old underside. This is the fix: the law (c) re-read and
   law (c5) wide_reach no longer refuse a holder in the air of a proved opening
   (the false finding of #9075). The `verify_prior` of generate reads this plan
   (`drill_prior::stage` -> `rest::prior_plan`), not the staged grid.
2. `rest/staged.rs:73` `StagedPrior::simulate` - unchanged: the `Source::Batch` arm
   is same-setup `Held::Plain` stock only (`same_setup_held`), so its `into_tops`
   never sees the Carried arm. A setup-crossing document exits this function early
   through `carried_grid` (below), which keeps the raw tops.
3. `rest/declared_over.rs:97` `cut_by` - unchanged: it constructs
   `Held::Plain(Stock::Column(dex))` (:93) before its `into_tops`, so a declared
   block is plain stock cut by the ops that cut it.
4. `rest/standing.rs:141` `standing_stock` - the stock the program sim enters the
   setup with (the Carried arm, via `into_tops`). Air columns read air now. It
   feeds `setup_probe_aim.rs`, `standing_top.rs` and `standing_way.rs`.
5. `rest/standing.rs:238` `carried_placed_body` - the carried body of active pattern
   placements. Same change.
6. `rest/setup_sure.rs:65` `box_on_lattice` - reads the lattice only ("the carried
   columns give only the lattice, never a height"). `display` clones the dex and
   changes values, never the lattice: nothing changes for it.
7. `rest/highest.rs:128-129` `opened()` - unchanged: the Carried arm goes through
   `into_body` (:128) and runs its own 3x3 `free()` + `recorded(&dex, &rim)`
   reading (:131-140), whose `empty_at` already read a proved opening as air;
   only the `Held::Plain` arm (:129) reaches `into_tops`, unchanged.
8. `stock_state/mod.rs:244` - the chain-sim finish: unchanged, `column()`
   (:251-256) enforces `Held::Plain(Stock::Column(dex))` ("only a same-setup
   column stock can use the stock chain"), so its `into_tops` never sees the
   Carried arm.
9. `operation/standing_way.rs:339` - the pattern-copy standing way. Air columns read
   air now.
10. `rest/standing.rs:167` `standing_from` - the stock the program sim enters a
    setup with when another part lies in `from` (#9854), via `route::route` and
    `carry::walk` into `into_tops`. It feeds `setup_stock_probe::top_of_other`
    (setup_stock_probe.rs:69). It came in with #9900. The change is on the safe
    side: a column that is now air gives "no material stands there", and the
    post stays held.

**Two carried-body readers that keep the raw tops.** They read the carried `Body`
directly, never through `into_tops`, and the second rework head keeps them raw on
purpose: the raw top stands at or above the judged one ("more material, never
less"), so both readings are on the safe side for a cut - the rest mask believes
more stock than the judged grid, and a probe aims at or above the judged top,
where air is safe for the probe body and material is not.

- `rest/across.rs:181` `carried_grid` - the crossing chain's body tops, a raw
  `b.dex` clone (its doc: "a column cut through on its far side still reads its
  standing top - more material, never less"). It feeds the staged rest mask of a
  setup-crossing document (`rest/staged.rs:132`). Probe of the second rework
  head: `Setup2_X180 center(0,0): staged_rest_mask=Some(30.0)` while
  `verify_prior=Some(-inf)` - the mask disagrees with the judged grid on the safe
  side. Switching it to `display` tightens the mask of every setup-crossing
  document and needs its own pin and its own word; it stays raw with this record.
- `rest/across.rs:276` `carried_body_bounds` - the incoming body's bounds and
  grid, raw `body.dex` (:284). It feeds the unpatterned `setup_probe_aim.rs:102`.
  Probe: an unpatterned `Setup1 -> Setup2 (X180)` `SetupProbe` succeeds probing
  `Z=30.0` in empty air (`gen_ok=true`), while wrapping the opening in a
  `PatternFolder` reads through `carried_placed_body` (`rest/standing.rs:238` ->
  `into_tops` -> `b.display()`) and refuses. Same reason: kept raw, not switched
  in this PR; the patterned path already refuses.

`prior_material_top` (#5622, verify/prior.rs:365) does not read the raw tops: it reads
the retained carried spans through `carried_top_in_disk` (history, fail-closed) and
falls back to `prior_surface`. Its reading is unchanged. The drill laws keep their
memory of recorded cuts per column; no law in the tree needs a new one for this fix.

**Why there.** The issue names the cause: `Held::into_tops` gives tops only, floors
gone, so readers see a full column. `Body::display` already makes the column air for
the view, and the verdict path already uses it; the rest grid was the one reading
left with the old finite height. The change is one arm of one function, and it makes
the grid agree with its own doc ("The tops standing") and with `empty_at`.

**What was considered and dropped.**

- A repair at the verify feed alone (generate.rs:5058-5064): the same false reading
  flows to every reader of the rest grid, and the grid would then disagree with
  itself between laws. Dropped.
- A per-column memory of carried spans with a limit, for a law that asks at many
  points (the note of the issue): nothing in the tree asks that today; `display`
  gives the air per column from the floors the body already keeps. Dropped; the note
  stands if a law later needs it.
- The version bump 8 -> 9 with the fixture re-stamp: the first head of this PR
  carried it (and passed the full verification), and the coordinator's decision
  replaced it with the scoped salt. The bump moved every stamp of every
  project and churned 75 stamp lines of 29 example projects plus nine test
  constants, while the fix reaches only the operations of carried setups.
  Dropped.
- A finer scope than the setup's carry (by operation kind, or by a probe of
  the carried grid at stamp time): a grid probe would simulate the carry on
  every status read, and a kind scope risks missing a kind that reads the
  grid. Dropped.
- The salt gated on `setup_stock::uses_carried_stock` (the first rework head's
  scope, above): the review of that head proved it both under- and over-scopes.
  Under: a same-hold `StockSource::Own` setup behind a flipped setup is entered
  through an `Entry::Clip`, carries no `FromPrevious` stock of its own, and got
  no salt, while its `standing_stock` reading still changed - a cache saved
  before the fix could post silently (probe: `ProbeWCS2` Ok at Z 30 air under
  the raw reading, refused under the judged one, with `stamp_moved == false`).
  Over: an unturned, Z-rotated or side-on carried setup got the salt although
  its floor is not judged and its reading does not change (#8184170493,
  #8187482273). The second rework head derived the salt from the carry walk
  instead; the third rework head corrected its reach (above, and the record
  there): the walk between neighbour setups is not the condition, because the
  stock passes an empty setup in one carry.
- The salt from the reader chain (`rest::carried_turns`, and the segments behind
  a clip that `standing_stock` walks), the review of the second head's other
  option: the chain drops every setup whose operations are not sim steps
  (#9143) and stops at a clip, so a document whose setups carry no operations -
  and the own-stock setup behind a flip that the review's row asked for - reads
  no turn at all. The composed-turn rule above covers both. Dropped.

**What it would cost to change later.** Going back to the raw tops brings the false
refusal back (a turned-over opening reads as stock again), and a cache saved under
the salt would then read Ok with the old findings: dropping the salt per project
leaves that gap, so the salt stands with the fix. The #3704 discipline stands for
later changes: a fix that moves generator output bumps the version or writes a
scoped salt in the same PR.

**The word before the merge.** The issue carries the note: "More than one law reads
this grid. A repair at `into_tops` makes some of them accept a program that they
refuse now. Such a change needs the word of the maintainer before its merge." The PR
carries this note; the merge waits for that word.
