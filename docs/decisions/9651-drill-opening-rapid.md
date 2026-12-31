# docs/decisions/9651-drill-opening-rapid.md

## #9651 - the drill chain opens with a rapid over the first hole

**What was decided.** The drilling chain (`crates/motion/src/drilling/cycle.rs`)
is seeded with `PathBuilder::approached` instead of `PathBuilder::new`. With
the clearance plane at or below the R plane the seed already stands on the R
plane, the generator's own rapid to the R plane is a zero-length move the
builder drops, and before the fix the first recorded motion was the hole's
cut - a feed out of the tool-change position in the posted program. The
approach law states a zero-length rapid at the seed ahead of the first
non-rapid move, so every Drill cycle (Drill, Peck, Deep with and without the
deep-hole group, taps, bores) now opens with a rapid over the first hole.

**Why.** #690's posted-program law: the first motion after the tool call is
a rapid on the clearance plane, never a feed out of the tool-change position.
#9651 reported the law broken for the drilling chain when the clearance sits
at or below the R plane (Centroid mill and the lathe posts posted a slanted
feed through the part; verify stayed silent). The other clearance-seeded
generators (sinker, picks, side, deburr, thread entry, the 2-D and 3-D
machining families) already use `approached`; the drilling chain was the
remaining generator seeded at a height that can equal its own first move.

**What was considered and dropped.**

- `push_standing(MoveKind::Rapid, ...)` stated ahead of the first cut by
  hand in `cycle.rs`: dropped - it would need a new branch per cycle kind or
  a pre-loop push that fires even when the generator's own rapid has real
  length (changing the over-R chain, which must stay byte-identical).
  `open()` fires only when the first move is not a rapid, so the over-R
  chain is untouched by construction.
- Seeding the builder at `clearance_z` alone (no `.max(r_z)`): dropped - the
  seed height law (`start_z = clearance.max(r_z)`) keeps the two truths in
  agreement bit for bit, and the hop plane reads the same value.
- Changing `PathBuilder::push` to state an opening rapid for every path:
  dropped - the approach is a property of a generator's seeding law
  (#690's clearance-seeded paths), not of every builder; a lathe seeded at
  its own station and a hole list seeded on its first hole keep their
  behaviour (`seat_approach`'s doc names them).

**What it would cost to change later.** The one line at the seed is the
whole mechanism; reverting it restores the old chain exactly (the over-R
chain never changes). The pinning tests (`crates/motion/src/drilling/tests_opening_rapid.rs`,
`crates/app/tests/drill_opening_rapid.rs`) fail if a future change drops the
opening rapid or alters the over-R chain.
## Rework (PR #9923, decision 8196399293) - the opening rapid stays inside the group

**What changed after the first push.** The first repair moved the rapid ahead
of the cycle group in the posted text. The coordinator's second pre-read
(8196336717) showed two faults in that shape: it would have changed the canned
programs of `main`, and three lathe posts would have lost their #1026 refusal.
The rework decision keeps the generator's law (the chain opens with the rapid,
as above) and repairs the readers instead:

- **One helper gives the cut place.** `Cycle::cut` (`crates/cl/src/cl/cycle.rs`)
  over `opening_rapid` skips a leading opening rapid of no length (a Rapid at
  the hole's anchor xy at the R plane, within 1e-6) and returns the index of
  the cut. Each reader that needs the place of the cut uses it:
  `post/fine_bore.rs` (the G76 shift reading), `sim/verify/fine_bore.rs`,
  `sim/verify/reach.rs`, `sim/verify/prior.rs`,
  `sim/verify/kerf_stock_top.rs`, and `motion/drilling/axial.rs` - the census
  of `first_move` readers found the axial reader as the extra one. The canned
  posted text and the lathe refusals stay as on `main`: no reader changes what
  a post writes. One truth for the record (the round-2 review's NIT): this
  holds where the post writes the cycle as a canned cycle. A post that writes
  the cycle as plain moves gets one more line - a rapid to the point where the
  tool stands, before the first feed (a plain Drill with the clearance at R on
  `grbl`, `carvera` and `fluidnc`). It is harmless: that line is the opening
  rapid of #690's law, which a plain-move post had no reason to state before.
  **The tinyg reading** (the round-5 review, `pullrequestreview 6555383936`):
  tinyg's `startXY` refuses a first *cutting* move that does not start above
  the stock. With the opening rapid the chain at R opens with a rapid, so
  that check does not run and the refusal `main` stated for a Drill at R goes
  away. **Chosen: the record, not a post-side guard.** The unsafe job is
  still held by name: the app's first-traverse law holds a clearance under
  the stock or the fixture top (`crates/app/tests/first_traverse.rs` pins
  the clamp row), and the TinyG 3-axis machine holds by its own check. tinyg
  is not in the one-more-line list: that list names the posts whose canned
  output grows a line, and tinyg's new line is the opening rapid of #690's
  law, which the matrix row already covers.
- **The salt for old paths** (`crates/app/src/operation/stamp_9651.rs`): the
  Drill stamp salts a cache whose clearance stands at or below the R plane -
  there the opening rapid replaced the dropped zero-length move and the chain
  changed, so those caches read Stale once. With the clearance over R the
  generator's own rapid has real length and the chain is unchanged: no salt,
  the control keeps its stamp. The salt reads the two heights resolved,
  through the generator's own seam (`resolve_params_folded`, the op's tilt
  frame when it states one): a reference height compares by the number the
  generator used, never by the word it stands as, so a Drill the panel made
  (reference heights) salts too. A height that does not resolve cannot be
  compared here, so the salt is written - never silent when it cannot
  compare. No GENERATOR_OUTPUT_VERSION bump: the salt is scoped to the Drill
  variant, every other op's stream is unchanged.
- **The rows.** The posted-text rows carry the job of the issue: with the
  deep-hole group set, the six posts the issue names (Centroid mill, Fanuc,
  Haas, Centroid, Doosan Puma and Sinumerik Lathe) must write the group job
  with a rapid first - red on `main` for five of the six (each posted a feed
  first: `G01 ... Z48`), green on this tree. Centroid mill is the exception
  on its first op: the generator's known-position approach states a rapid
  there, and its feed-first reading appears on the second op of a same-tool
  two-op job (the round-5 review's run; the test's doc says the same). The
  postable row (R 2 over the top,
  clearance 1 over the top) proves a job a user can post opens with a rapid
  through the app path; it is green on `main` too - not because a clearance
  under R opened with a rapid there (main seeds the chain at
  `clearance_z.max(r_z)`, `crates/motion/src/drilling/cycle.rs`: under R the
  chain starts with the cut, as at R), but because the Haas post states its
  own traverse at the program start (`xyFirst` in `assets/posts/haas.cps`,
  #1633/#5201: the safe-Z lift, then X Y, then Z), so the first posted
  motion line is a rapid whatever the chain's first motion is - the review's
  reading, checked against the post script here, not run. So it is a
  postability guard, not a red pin.
  The fine-bore row pins the Haas G76 at R through the helper's cut
  place (red at the first PR head: "no shift move at the bottom of its
  chain" - the anchor occupied the first-move slot the shift reading needed).
  The clamp row pins the safety law the pre-read asked to keep: a clamp higher
  than a clearance at R holds the post by the name of the clamp; green on both
  trees.
- **The salt pin** (`crates/app/tests/drill_saved_before_9651.rs` + fixture
  `fixtures/drill_opening_rapid_pre_9651.camproj`, recorded at 35a7785693 -
  the tree before #9651, GENERATOR_OUTPUT_VERSION 8): a project saved before
  the fix loads its at-R and under-R drill caches Stale once and the post
  refuses them by name; the over-R control keeps its stamp; regenerated, the
  document posts. Red without the salt (`Ok` vs `Stale`), green with it. The
  fixture is never re-recorded on a later tree: it must hold the old law's
  path.
- **The lathe first block is not of this PR.** With no law reading a lathe's
  first traverse (`mill_order` is false for a lathe, `judge` returns before it
  reads), Fanuc, Haas and Centroid Lathe write `G00 X0. Z<R>` from the place
  where the tool stands. Filed as its own issue #9950 (P1, area:post) with the
  lines of the pre-read.

**Watch at merge time.** The pin fixture and the DO control assume
GENERATOR_OUTPUT_VERSION stays 8 and the app lib's Drill stamp inputs stay
field-identical since 35a7785693 (verified: `git diff 35a7785693 <head> --
crates/app/src/` empty at the rework start). If `main` bumps the version or
adds a stamp input to another op before this merges, the over-R control and
the fixture's stamps must be re-checked against the new tree.

## Review round 1 (PR #9923) - the salt reads resolved heights

The two counted reviews of this PR (a `P1` safety floor, both ordered at the
same head f18f1d4f3f) returned the same BLOCKER, one NIT on the decision
text and one NIT outside the diff. All are answered here; the records are
the reviews themselves (pullrequestreview 6552036304 and 6552566828).

- **The BLOCKER: the salt skipped reference heights.** The first form of the
  salt compared the two heights as they stand (`is_fixed()` on both, then
  `offset <= offset`). A height that is a reference - what the panel makes: a
  fresh Drill's R is "Top of model" + 2 and its clearance reads from "Top of
  stock" - took no salt, while the generator reads the resolved numbers and
  the old path still posted the slanted feed. The review ran it: a project
  saved with the old path, both heights "Top of stock" + 2 over a Z40 stock
  top, loads `Ok` on the fixed head and posts `G01 X20. Y15. Z40. F100.` as
  its first motion. **Chosen:** the salt now resolves the two heights
  through the generator's own seam (`resolve_params_folded` with the op's
  tilt frame - the same call `job.rs` makes) and salts unless both heights
  resolve AND the resolved clearance stands over the resolved R plane. A
  height that does not resolve takes the salt: never silent when it cannot
  compare (the review's rule for the class). **Dropped:** the earlier
  fixed-numbers-only limit, which the decision text above had stated as
  intended; that text is corrected in place.
- **The NIT: the postable row's reason.** The row's green-on-`main` was
  attributed to "the clearance under R already opened with a rapid" there.
  The review is right that this does not agree with the code: `main` seeds
  the chain at `clearance_z.max(r_z)` (`crates/motion/src/drilling/cycle.rs`),
  so under R the chain starts with the cut, as at R. The row is green on
  `main` because the Haas post states its own traverse at the program start
  (`xyFirst` in `assets/posts/haas.cps`, #1633/#5201: the safe-Z lift, then
  X Y, then Z), so the first posted motion line is a rapid whatever the
  chain's first motion is. **Chosen:** name the post as the cause (the
  review's first option), checked against the post script, not run.
  **Dropped:** running the row with Centroid mill as a red pin (the review's
  second option) - it needs a `main` build for a fact the script already
  states.
- **The pins** (`crates/app/tests/drill_saved_before_9651.rs`, second
  fixture `fixtures/drill_refheights_pre_9651.camproj`, recorded at
  35a7785693): RR carries both heights as references resolving to the R
  plane (42 at 42) and loads Stale; RM mixes one reference and one fixed
  height (42 and 42) and loads Stale; RC is the control - a reference
  clearance 8 over the stock top (48) over the fixed R (42) - and keeps its
  stamp Ok. Red without the resolved comparison (the review's own probe),
  green with it.
- **The second review: the same BLOCKER, and the pair it names.** The second
  review ran the panel's own shape - clearance "Top of stock" + 2, R "Top of
  model" + 2, the two tops at Z40, Centroid CNC12 Mill, cycle Deep with the
  group: the old file opens `Ok` and posts `S1800 M03 / M08 / G01 X20. Y20.
  Z40. F100.`. One rule closes both reviews: resolve the heights as the
  generator does, and write the salt when one does not resolve - the fix
  above. It also noted the traverse salts are no model for the old limit:
  they compare no heights (they read the kind, the tilt, the machine and the
  post), so none of them is silent for a reference height. **Chosen:** the
  pin set carries the pair as RN - the clearance reads from the stock, the R
  plane from the model, so both heights resolve to 42 and the clearance is
  not over R - beside RR, RM, RC and the over-R control. The fixture's world
  carries a part whose top stands at the stock top (Z40), so "Top of model"
  resolves; the part stands BESIDE the hole, not under it. The first
  re-recording stood it under the hole and the post gate blocked the
  regenerated document: the model is the part's final geometry, and a solid
  part under the hole is a true gouge the program must not post (the sim's
  drill atom cuts the hole into the stock, and the deviation reads the cut
  as below the model - the refusal is correct, not a defect of the pin). The
  part beside the hole keeps the pin's semantics - both heights resolve to
  42 - and lets the regenerated document post, which the pin must show. The
  fixture was recorded once more on the same tree before #9651 (35a7785693)
  with RN joined; it is never recorded on a later tree, and the first
  fixture (fixed heights) is untouched.
- **The NIT outside the diff: the approach comment.**
  `crates/cl/src/cl/path_approach.rs` said the opening rapid "lands before
  any move is recorded, so no cycle, comp span or note index ever shifts".
  For the drill chain that is not true of the cycle: `first_move` is taken
  before the first push, so the rapid is move 0 of the first cycle and the
  cut is move 1. **Chosen:** the comment now says so and names `Cycle::cut`
  - the reader that steps past the opening rapid (#9651) - as the stable
  place of the cut. **Dropped:** leaving the comment as it stood; it stated
  a fact the drill chain does not hold.
- **The merge of `main` in the same push.** The branch conflicts with `main`
  in `stamp.rs`: `main` added the #8692 salt call right after #8191, where
  #9651's call also sits. Both sides added - keep both, in order. The merge
  keeps the fixture's controls sound: #8692 salts only the planner kinds
  (Adaptive2D Spiral, Pocket3D/MultiAxisRough/RotaryOffset under Adaptive -
  never a Drill), and #9402's term in `stamp_9001` salts only tilted ops;
  the fixture's ops are untilted Drills, so their stamp stream is unchanged
  by the merge (GENERATOR_OUTPUT_VERSION stays 8 on both sides).

## Review round 2 (PR #9923, head 2196f760a7) - the Gate map header and the text fixes

The third counted review (pullrequestreview 6553994665, posted
2026-12-30T01:35:55Z, the `P1` safety floor) closed both earlier BLOCKERs (the salt at reference heights:
its own 441-project probe found 0 missed and 0 stale for no reason, and its
three named mutations each went red and were removed) and returned 1 BLOCKER,
2 SHOULD-FIX and 2 NIT. All are answered here; the record is the review
itself (pullrequestreview at 2026-12-30T01:35:55Z).

- **The BLOCKER: the new suite had no `Gate map` header**, so the xtask pin
  `no_gate_map_names_a_moved_module_as_app` (the quick-plan step `xtask gate
  map pin`) was red on this head merged with `main`. **Chosen:** the header
  the review proposed - `motion::drilling (the opening rapid), cl::cycle,
  camcraft_post (every mill and lathe post)` - with one clause added:
  `app::posting (the app path and the post refusal)`, the module the
  postable row reads. None of the four is a moved module as `app::<m>`. The
  pin test is green with it, and the whole `gate_maps_tests` module passes.
  **Dropped:** the first fix's map (`app::commands`, `app::operation`,
  `app::posting`): it named the job-setup scaffolding, not the behaviour the
  suite pins, so a change in `motion::drilling` or `cl::cycle` would not
  re-run it.
- **The class of the finding, for the record:** a step of the quick plan that
  nobody ran. The review's one rule closes it: run `cargo xtask gate quick`
  on the new head and put its table in the PR body, not a list of chosen
  steps. The r3 table (a list of chosen steps, comment 8205666959) did not
  carry the pin step, so the red step was invisible to it. The next gate
  record on this PR is the quick plan's own table.
- **The NIT: "the canned posted text stays as on `main`"** is true only where
  the post writes a canned cycle. **Chosen:** the rework entry above now says
  so - a post that writes the cycle as plain moves gets one more line, a
  rapid to the point where the tool stands before the first feed (`grbl`,
  `carvera`, `fluidnc` on a plain Drill at R). It is harmless: that line is
  the opening rapid of #690's law.
- **The NIT: the tilt text in `stamp_9651.rs`** described a case that does
  not exist - a Drill has no tilt, `OpParams::tilt` gives `None` for it, so
  the frame is always `None` and the heights resolve verbatim. **Chosen:**
  the module doc and the comment now say so; the code is unchanged (the
  frame argument keeps the call identical to the generator's seam, and a
  future tilted Drill would follow it). **Noted, no change:** a Drill with
  cross holes gets the salt although its chain (`drilling/cross.rs`) did not
  change - it reads Stale one time for no reason. That is the safe direction
  (the post refuses until the op regenerates), so the salt stays as it is.
- **The SHOULD-FIX: the PR body** still named the head f18f1d4f3f and stated
  "Both heights must be fixed numbers to compare" - the first form of the
  salt, dropped in round 1. **Chosen:** the body is rewritten at the next
  push: the head, the salt text (resolved heights, a height that does not
  resolve takes the salt), the canned-text truth, and the quick plan's table.
- **The SHOULD-FIX: the 601-line test file** (the limit is about 400). The
  review states it does not hold the merge (other test files on `main` are
  longer). **Chosen: deferred, recorded.** The file is one cohesive suite
  (six tests and the posted-text readers they share); splitting the readers
  into a support module is cosmetic and would move verified code into a new
  file for this push, which the coordinator's order scopes to the BLOCKER
  and the gate table. The split is recorded here as future work on this file.
  (The round-5 review made the split a BLOCKER; it is done there - see the
  round-5 section below.)

## Review round 5 (PR #9923, head 158b8ef65b)

The two counted reviews of this head: the first reviewer's `pullrequestreview
6555327501` (3 BLOCKER, 2 SHOULD-FIX, 3 NIT) and the second reviewer's
`pullrequestreview 6555383936` (1 BLOCKER, 2 SHOULD-FIX, 1 NIT). Both name
the same Klartext BLOCKER. This section records the response to each row;
the gate table and the rows of both reviews go on the PR.

- **The BLOCKER (both reviews): Klartext refuses the right-hand cycles at or
  under R.** With the clearance at or below the R plane the builder's opening
  rapid has no length, and the dump opens the hole group with it
  (`[CYCLE]`, the zero-length rapid, the plunge, the lift). The Klartext post
  read that first rapid as a chain break and refused every native cycle kind
  ("the hole chain is not the motion of cycle 200/206/207"); the second reviewer's run
  (Picomax 55, stock top Z20, R 22, Spot/Drill/Peck/Deep, one plunge)
  refused at clearance 22 and 21 and wrote at 27. **Chosen: the post consumes
  the opening rapid.** In `holeMove`
  (`assets/posts/heidenhain-klartext.cps`), after the explicit-chain guard: a
  rapid that ends at the hole's XY at the R plane and at the chain's current
  point, while no step of the hole is used yet, is the cycle's own opening -
  consume it and hold the chain. This is the repair both reviews state, and
  it matches the generator's own helper: the same anchor, the same plane, the
  same tolerance (`opening_rapid` in `crates/cl/src/cl/cycle.rs`).
  **Safety:** the lift rapid has real travel (the bottom stands below R and
  the depth is enforced), an inter-hole rapid arrives with another anchor or
  with the steps used, an explicit chain (`native: false`) returns before the
  branch, and a malformed stream still refuses at the check below - the
  branch can only fire on a stream that refused before, so no posted program
  changes and no golden can move.
  **Pin:** `the_native_klartext_cycles_post_at_r_and_below_r_as_over_r`
  (`crates/app/tests/drill_opening_rapid.rs`): six cycle kinds (Spot, Drill,
  one-plunge Peck, one-plunge Deep, rigid tap, floating tap) on the qualified
  machine (Fehlmann Picomax 55 (iTNC 530), mounted through the app's own
  loader) - the control row over R posts and writes its cycle word
  (200/207/206), and at R and below R the same job is not refused and writes
  the same word. **Fixture geometry (the pin's first run):** the dump's
  stock top stands 10 mm below the R plane and the hole's entry surface is
  it. The post's standing `onSection` law refuses a clearance plane at or
  below the stock top ("the operation must start at or above ClearancePlane,
  above the stock") - the reviews' runs had the stock below R (stock top
  Z20, R 22), so that law was never the refusal they named. With the stock
  top at R the post refuses before the cycle logic, and the at-or-below-R
  rows would pin the wrong law.
- **The BLOCKER: an agent id in this file.** A round-1 record named a
  reviewer by its agent id. **Chosen:** the record names the review by its
  GitHub record (`pullrequestreview 6553994665`), and no file of the
  repository names an agent id (AGENTS.md "No agent ids in documents").
- **The BLOCKER: the 606-line test file.** **Chosen: split, this push.** The
  suite is now four files, each under the law: the root `drill_opening_rapid.rs`
  (the tests), `support.rs` (the shared fixtures), `words.rs` (the posted-text
  readers and the law of #690), and `klartext.rs` (the Klartext row's machine
  and job fixtures). The round-2 deferral stands superseded: the
  coordinator's round-5 order names the split a BLOCKER. The split moved no
  verified assertion - the test names and bodies are unchanged.
- **the second reviewer's SHOULD-FIX: pin the cut helper and the acquittal.**
  **Chosen: both pins, in their own crates.** `Cycle::cut` now has its unit
  tests (`crates/cl/src/cl/cycle.rs`): at R (the zero-length opening rapid
  inside the group, `first_move` at it - the cut steps past it to the plunge),
  over R (the rapid outside the group - the same plunge), the second hole (the
  traverse to it ends at its anchor at R; the stamped `first_move` stands past
  it, and a record pointing at the traverse itself still cuts at the plunge),
  and a record past the chain (no cut). The acquittal row
  (`crates/sim/src/verify/prior_cycle_tests.rs`, wired like the three sibling
  test modules of `prior.rs`): at R the holder hit at the cycle's cut stands -
  the exemption names the cut, past the opening rapid - while a traverse over
  the same cleared stock is acquitted. `prior_tests.rs` is 419 lines on
  `main`, so the row goes in a sibling module and no file grows past the law.
  The mutation the review ran (the helper not skipping the opening rapid)
  reddens the unit test and this row; before the round it reddened only the
  Haas fine-bore row.
- **the second reviewer's SHOULD-FIX: the tinyg refusal that went away.** Recorded in the
  bullet "One helper gives the cut place" above: the `startXY` check does not
  run when the chain opens with a rapid, and the unsafe job is held by the
  first-traverse law and the machine's own check. **Chosen: the record, not a
  post-side guard** - the guard would refuse a job the laws already judge,
  and the matrix row covers tinyg's new line.
- **the second reviewer's NIT: the viewer mark at `first_move`.** The viewer maps the
  canned-cycle line at the group's first move; at or under R that is now the
  R plane (the opening rapid of hole 1). **Noted, no change:** it is a viewer
  mark, not posted text, and the mark stands where the tool enters the cycle.
- **the first reviewer's SHOULD-FIX 4: the targeted heavy record.** The PR body names
  the P1 targeted heavy step (`app heavy: drill_prior`) with the final head
  sha and its result (the gate record goes on the PR at the push).
- **the first reviewer's SHOULD-FIX 5: the two suite files past 400**
  (`fine_bore_cycle.rs` 418, `first_traverse.rs` 430). **Chosen: recorded
  deferral, by the review's own alternative.** The at-R rows are pinned to
  their own suite harness (the clamp fixture of `first_traverse`, the G76 job
  of `fine_bore_cycle`); moving them to the #9651 module would duplicate the
  fixtures and push `support.rs` past the law. The review allows "keep under
  ~400 when next touched". The new at-R rows of this round are in the #9651
  module, as the review allows.
- **the first reviewer's NIT 6: the "red for all six" claim.** False for centroid-mill:
  its first op already opens with a rapid (the generator's known-position
  approach), and its feed-first reading appears on the second op of a
  same-tool two-op job. **Chosen:** the test doc and the row above now say
  five of the six.
- **the first reviewer's NIT 7: the PR body's `Fixes #9651` line.** Moved to the last
  line of the body at the push.
- **the first reviewer's NIT 8: the missing trailing newlines** (`stamp_9651.rs`,
  `tests_opening_rapid.rs`, `drill_saved_before_9651.rs`). **Chosen:** each
  file ends with its newline now.
- **Considered and dropped:** keeping the tinyg `startXY` check for this case
  (above - the record holds, the laws hold the unsafe job); moving the two
  suite files' at-R rows now (above - fixture duplication); a viewer-map
  change (above - a mark, not text).
