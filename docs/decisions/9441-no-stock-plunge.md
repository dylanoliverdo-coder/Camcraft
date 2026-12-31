## #9441 - 2D Pocket and 2D Offset with no declared stock: the feed plunge into part metal above Top of Part

**What was decided.**

- The refusal lives on the verify side: law (d4) (`sim::verify::thin_stock`)
  reads the part's own facets when the setup declares no stock and the
  model is the source. The issue accepts each of "refused by name" and
  "not made"; the verify-side refusal is the smaller change and reuses
  the #7469 / #5681 machinery - `Warning::CenterCutPlunge` names the
  move and holds the post.
- What the tree does (measured on this branch, 2026-12-27, and
  re-measured on the review of PR #9475 by m3-jay and mkinney): on a
  SOLID block - the fixture of the first pins - the planner never makes
  the raw feed descent: with no stock the footprint is None,
  `over_stock` is true everywhere, and `plan_core` substitutes the
  axial entry descent with a helix (arcs) or a ramp (diagonal), and the
  law reads neither; the job posts. On the issue's own HOLED block the
  planner DOES make the straight feed, at (10.200, -6.200) from 2 mm
  over Top of Part to Top of Part, upright and on the B90 plane, for
  2D Pocket and 2D Offset - and the (d4) reading refuses it by name.
  The issue's requirement "refused by name, or not made" is met by the
  refusal on the issue's own world, and by "not made" on the solid
  block. The reading is also the backstop for the paths that do emit a
  raw axial descent on the solid block: the second dive
  (`link_at_depth`, `descent_dive.rs`), a planner that lets the entry
  through (the open #9244 changes `levels.rs`, which holds the
  `over_stock` computation), and future trees. There the reading
  refuses by name.
- Upright arm (generate.rs): `thin_stock` is
  `judged_stock.or_else(stock source -> material facets)` and also
  `.or_else(no declared stock && the source is not the stock && no
  doubt about the program ahead -> the part's facets, missed: None)`.
  With `missed: None` a rapid reads nothing and only a feed descent
  reads the whole footprint: the band-transition rapids stay unread,
  which matches the regenerated pocket #7469 posted. The reading holds
  back when a program ahead cannot be staged (`doubted` - `stage` gives
  no plan without a declared stock): the part facets are then the UNCUT
  metal, and the program ahead may have cut it away with no sure grid
  to acquit a conviction against (m3-jay's section 2 measured the false
  refusal: A cut 2785 of 2785 disc points at the feed, and the post was
  still held). Where the existing acquittal machinery
  (`acquit_dives`, `acquit_plunges_in_proved_holes`) can stage the
  program ahead, the job is judged against what it left standing, as
  before; where it cannot, the reading holds back and the path carries
  the note below.
- Tilted arm: the plane's verify runs no prior grid and no acquittal -
  the `prior_reread` acquittals walk the upright branch only - so the
  part mesh still shows metal an operation ahead cut away. Reading it
  would refuse a correct job, the worst failure. The reading therefore
  holds back when a program ahead cannot be staged:
  `judged_stock.is_none() && src != Stock && !doubted
  && proved_plunge_holes.is_empty()`. (The first version of this fix
  used `!verify_prior.has_ahead()` there; that term is false on every
  tilted plane - `stage` gives a tilted job no plan, also with a
  program ahead - so it held nothing back, and mkinney's 96 rows with
  an operation ahead were refused with no note. `doubted` is the
  signal that works in both arms.) A multi-operation job, a job with
  proved holes ahead, or a job with declared stock on a tilted plane
  stays uncovered - the status quo. (The note covers a program ahead
  that cannot be staged and proved holes on a tilted plane; a declared
  stock is #7469's ground and carries no note from this law.)
- "It is not silent": a job whose check is scoped out - a program ahead
  that cannot be staged (`doubted`), or a proved hole ahead on a tilted
  plane - carries a path note in BOTH arms saying the thin-stock plunge
  check did not run and why, instead of passing without a verdict
  (m3-jay: the held-back reading judges no job with an operation ahead,
  also where that operation did not touch the metal, so the note is
  necessary in both arms with the same condition). The note's condition
  is the reading's condition negated inside the same guard.
- Salt: `stamp_9441` salts the stamp of the seven area kinds under a
  tool that is not centre-cutting when no stock is declared
  (`effective_stock_entity` without the `CopiedStock` mark). A
  `CopiedStock` setup reads as no stock here, but `effective_stock_facets`
  gives its facets, so `judged_stock` is Some and the reading does not
  run: those paths go Stale one time with no change of the verdict -
  safe, but not the exact firing condition (m3-jay's NIT). A pocket
  cache saved before this fix loads Stale and refuses to post until it
  regenerates. A posed tilted operation whose reading can hold back
  also salts the digest of the operations-ahead chain - the term an
  unposed operation's stamp already carries, absent while nothing ahead
  cuts (the inert-data law): the held-back reading makes the verdict
  depend on that program, so deleting it makes the cache Stale and the
  post refuses (uma-tbob's gap: without the term, a tilted B stayed Ok
  with a stored feed into metal standing again after the operation
  ahead was deleted). Suppressing it does NOT move the stamp - the
  digest reads the chain as planned - so the post gate is what refuses:
  `active_program::suppressed_dependencies` walks the operations ahead
  of each operation whose #9441 verdict reads the program ahead
  (`stamp_9441::reads_ahead_of_own_setup`, the structural conditions of
  the ahead term), and refuses by name (PR #9475 blocker,
  rock-tbacon/mkinney). The term is written directly into
  the hasher, not through `rest_term`: it is not the recorded R term,
  so a mismatch yields the stricter generic/regenerate wording - the
  safe direction.
- The refusal's move index (PR #9475 blocker, SHOULD-FIX): the
  thin-stock law judges the LOCAL path, so its `CenterCutPlunge` named
  a local move (11 on the blocker's job) while the refusal words read
  the index on the returned world path (the convicted feed is move 39
  there). `cl::frame::world_path` already built the map of local moves
  to world indices (the #108 probe re-point uses it) and kept it
  private; `world_path_with_starts` exposes it, the app wrapper
  delegates, and the generate arm re-points each convicted move through
  the map before the return - the same law as the #3035 / #3380
  world-path reading and the #108 probe re-point. Pinned by
  `the_tilted_refusal_names_the_move_of_the_returned_path`.

**Why.** The issue's own reading of main: `plunge_law::into_solid`
reads solid only below the given material top, and with no stock the
material top is Top of Part, so the metal above Top of Part is
invisible to the generator's plunge law; `thin_stock`'s law (d4)
returned when the context had no stock; and generate.rs gave a stock
only if the setup had one. The job fed straight through the metal and
posted with no warning - a silent wrong answer under the Prime
Directive. The part's own facets are the metal the tool actually meets,
so the law reads them and refuses by name.

**Considered and dropped.**

- Generator-side avoidance (the entry not feeding into the metal): a
  larger change to the planner and the entry ladder, and the issue
  accepts the verify-side refusal. Dropped.
- Reading the part facets on the tilted arm unconditionally: the plane
  cannot acquit a conviction against an operation ahead, so a second
  operation's plunge into metal the first cut away would be refused by
  name. A false refusal of a correct job is the worst failure; the
  scoping above is the price of running the check at all on a tilted
  plane. Dropped.
- `has_declared_stock` as the salt predicate: it reads only the setup's
  own stock entity, so a carried-stock setup whose origin declares
  stock would churn its stamps without the fix firing. Dropped for
  `effective_stock_entity` plus the `CopiedStock` check.
- Pinning a `CenterCutPlunge` conviction in the app tests: the first
  version of this file dropped it ("on this tree the planner does not
  make the feed descent for the issue's world"), which held for the
  solid block only. m3-jay's rows of PR #9475 measured the planner
  making the straight feed on the issue's own holed block at the point
  the issue names, upright and B90, so the conviction is now pinned
  end to end there
  (`the_issue_s_holed_block_refuses_the_plunge_upright_and_on_the_plane`),
  together with the ahead rows, the delete-Stale row and the
  zigzag/adaptive true-top rows. The sim test
  (`a_feed_plunge_over_a_hole_reads_air_and_over_metal_convicts`) still
  pins the conviction mechanism directly on hand-built moves: over the
  hole the feed reads air and passes, over the metal it convicts
  `CenterCutPlunge` and blocks the post.
- The gate's ahead walk for every tilted operation (mkinney's trial
  during the blocker review): wider than necessary - it would name
  suppressed programs for tilted jobs whose #9441 reading does not run
  (a centre-cutting tool, a declared stock, a kind the law does not
  read). The structural predicate of the ahead term
  (`reads_ahead_of_own_setup`) is the narrower rule the blocker's table
  asks for. Dropped for it.
- Re-pointing every `at`-carrying warning through the world map: the
  blocker named `CenterCutPlunge` with its evidence (move 11 vs 39);
  `RapidInStock` (the post's `kept_note` reads it) and `PlungeTooDeep`
  (the plunge-fault law, not the thin-stock law) were not traced on the
  tilted flow, and no blocker row or pin names them. Re-pointing
  untraced variants risks moving pinned messages for no measured
  fault. Left as they are; a future blocker row with evidence extends
  the same loop.

**Limits and follow-ups.**

- The declared-stock twin uses the issue's exact fixture: the part is
  a 30 x 22 x 15 block with a 7 x 8 through-hole (a closed tube mesh
  built from a `Region`, wound as `nest.rs`'s extrude), and the stock
  is the issue's 30 x 22 x 15 block of the same outline. The pocket
  region is then the stock minus the part section: the 7 x 8 hole
  column, which the 6 mm tool fits, and the issue measured that job
  posts. The first no-stock pins stay on the solid block - the simplest
  world that shows the substitution line, where the feed never reaches
  the law; the review-fix pins run the issue's own holed block, where
  the planner makes the feed and the law refuses it. A
  solid part cannot carry the issue's same-outline stock (the
  whole-model validator refuses: the part fills the whole stock
  outline), and a larger stock (60 x 50) leaves a 15 mm frame whose
  innermost ring does not reach the part wall - the uncut sliver there
  is stock metal, and the thin-stock law (#7469's, which #9441 leaves
  as it was) correctly convicts a raw second plunge into it, so that
  job must not post and is not the twin.
- The tilted pin runs at the generate level: no machine is loaded (the
  issue's tilted plane names `tilthead.mch`). The pin asserts the
  tilted job generates, makes moves, and carries no `CenterCutPlunge`
  refusal.
- Tilted with declared stock stays uncovered (the second effect of the
  issue, with a stock, is #9159's ground and posts there). A tilted
  multi-operation or proved-hole job gets the note, not a verdict;
  covering it needs the plane's verify to read a prior grid.
- The issue's second effect (centre-cutting tool, Blend on, Ramp: a
  straight feed through metal above Top of Part with no note) is not a
  requirement and is not pinned here.
- The refusal's advice text ("use a ramp or helix") does not help on
  the holed block: mkinney measured that every Helix and Ramp row there
  is refused too, upright and B90, at Top of Part 0.5-2 mm under the
  part top - the entry substitute still feeds into metal at that point.
  The reword is deferred: the same advice text serves the MCP advice
  path and is pinned by its tests, and changing it ripples through
  them. Recorded as a limitation, not fixed in this PR. The follow-up
  issue for the text is #9646 (the SHOULD-FIX of review 6528573235).
- Top of Part at the true part top on the holed block refuses the
  zigzag and the adaptive feeds (mkinney's section 3: the metal under
  the feeds is real - 81 and 671 of 2769 tool-disc columns measured -
  so the refusal is not false; the adaptive strategy falls back to
  offset rings with a `StrategyFallback` warning and is still
  refused). The zigzag and the offset-rings rows are pinned
  (`the_true_top_refuses_zigzag_but_not_offset_rings_on_the_holed_block`);
  the solid-block true-top pin stays as the contrast row. The adaptive
  row is measured evidence, not a pin: the reconstructed 2D Adaptive
  operation (Spiral method, Plunge entry, the pocket's numbers)
  generates a clean path on this tree with no `CenterCutPlunge` finding
  (lane 8, head eb21a32da6), and no field combination was found that
  forces the reviewer's rings-fallback path - the fallback is
  world-driven, and on this world the fallback rings cut clean at the
  true top. The row is recorded as measured, and the pin does not
  assert what the tree does not do.
- #9244 overlap: this issue was found while pre-reading #9244. #9244
  is open (conflicts, needs-rework) and changes generate.rs,
  descent_dive.rs and levels.rs. The overlap is small - the thin-stock
  wiring lines of generate.rs - but the two branches must not both
  move them without reading each other.

**Cost to change later.** Low to medium: the reading stands in two
places (the upright context's `thin_stock` expression and the tilted
arm's conditional plus the note), both guarded by `doubted`, and the
stamp carries the ahead-chain term for a posed tilted operation.
Widening the tilted reading to multi-operation jobs means giving the
plane's verify a prior grid to acquit against, and the note's
condition, the `doubted` guard and the stamp's ahead term must move
with it.