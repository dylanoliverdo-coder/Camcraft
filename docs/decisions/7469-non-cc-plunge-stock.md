## #7469 - a non-centre-cutting feed plunge into standing stock is refused before the post

**What was decided.** The verification law of #5681 (`thin_stock.rs`) was
extended into one rule instead of a second rule: `ThinStock.missed` became
`Option<&Region>` (`None` = prism stock, which box stock is), and the feed
descent of a tool that is not centre-cutting is now judged against the
**whole stock**, not only against the region the earlier cuts missed. The
old law's rapid-only read of the missed zone is unchanged, and a
centre-cutting tool still skips the feed descent entirely. The generator
(`generate.rs`) now hands the law the stock context for prism stock, which
it previously dropped with a `zip` that yielded `None` for box stock.

A second wiring gap kept the law silent for the issue's own job: a
stock-source operation (`"src": "stock"`) never reached the law at all,
because `resolve_stock_context` computes the judged stock only for a
non-stock source. For that operation the material *is* the stock, so the
verify context now falls back to the material's facets for
`SrcRef::Stock` - the same pattern the file already uses for the narrow
stock read. Without this the #7469 fixture passed end to end with only the
advisory `StrategyFallback` note, while the fix's own law tests passed:
the law was never given the stock.

A prior-operation conviction over a feed descent of a non-centre-cutting
tool (`Warning::CenterCutPlunge`) is acquitted only when the **full disc**
of the tool (`prior_surface`) stands at or below the descent's tip (within
`z_tol`) - over material the prior cleared, the rim standing over it too,
so a hole that clears the core but not the rim keeps the conviction. The
limit is the tolerance, not a stepdown: the code permits no depth of
descend below the prior surface. This rides the sure branch of
`acquit_dives`; it deliberately does **not** ride the setup_sure branch:
carried stock has no sure grid (#7236 doctrine), and a post-holding
finding over carried stock keeps its conviction.

The refusal names the operation, the tool and the place: a new
`plunge_named` appends `- tool <name>, plunge at X<..> Y<..> Z<..>` to the
CenterCutPlunge warning in the live post-warning branch and to the MCP
verify finding. The held-refusal text is untouched: a kept refusal names
its own generation's moves, not the current path's.

A stamp salt (`stamp_7469.rs`) makes caches written before this change
read stale for every area kind the law reads (Pocket3D, Pocket, Slot,
Adaptive2D, Offset2D, Circular, TrochoidalSlot - the seven `Mode::Area`
kinds) under a tool that is not centre-cutting, so an old cache cannot
post the program this law now refuses. The salt covers exactly the law's
reach: a kind the law convicts but the salt misses would keep posting its
pre-fix path with its pre-fix (silent) warnings.

**Why.** The issue's job (2D Adaptive, D8 non-centre-cutting mill, box
stock) posted a vertical feed `G1 ... Z6.5 F300` into the remaining stock
at the rim (X32.885 Y8.54) - a gouge-class silent wrong answer under the
Prime Directive. Two causes: box stock never reached the law at all (the
`zip` dropped it), and even when the law ran it skipped in-footprint
samples. The fix refuses the program before the post; it does not change
the old planner (#4895 decision stands, issue scope).

**What was considered and dropped.**
- A second, separate law for feed plunges: dropped - the scope says one
  rule with #5681, and the missed-region read stays one code path.
- Acquitting on the inner disc (`prior_plunge_surface`): dropped - a hole
  that clears the core but not the rim would silently acquit a rim dive,
  which is exactly the issue's failure. The full-disc read is the
  conservative one.
- A setup_sure acquittal for carried stock: dropped - #7236: carried stock
  has no sure grid; the stricter reading keeps the conviction.
- Enriching the held-refusal text: dropped - its move indices name the
  earlier generation's path, not the current one; a wrong place is worse
  than no place.
- Changing the old planner to ramp or helix instead of refusing: out of
  scope (the issue stays open for the correct toolpath via the new
  planner); the refusal is the safe output today.

**Cost to change later.** The law reads the whole stock for every feed
descent of a non-centre-cutting tool in area modes; a stock with many
facets makes that read longer (one metal-between test per footprint
sample). If that ever matters, the missed-region fast path can be widened
rather than the rule split. The salt is scoped to the seven area kinds and
one tool property; changing its reach is a small edit in `stamp_7469.rs`
(`applies`), and its test pins each kind.

**Air, pre-drilled and already-cut plunges stay permitted** (issue scope):
the law convicts only a descent with standing metal between the tip and
the surface, and the prior-clearance acquittal above keeps a dive over
material a previous operation cleared.

A plunge **down a hole a Drill ahead proved open** for this tool is also
permitted, and the permission reads the proof itself rather than re-reading
the stock: every arm that reads the proof (Pocket, Adaptive2D, Slot,
Pocket3D) stages its proved holes (centre, proved floor) into a list the
verify tail reads (`prior_reread::acquit_plunges_in_proved_holes`), and a
non-rapid descent whose centre stands within the proof's own clearance ring
(`ENTRY_CLEARANCE`, 0.1 mm) of a staged hole centre, with its tip at or
above the proved floor (− Z_TOL), has its `CenterCutPlunge` conviction stand
down. Design points:

- **Staged at proof time, not at the verify tail.** The prior grid is
  mutated between the proof (`ls.remaining`, `ls.carry_need`) and the tail;
  a tail-time re-read of the hole could read the level-cut surface instead
  of the drill floor and acquit wrongly. The staged list captures exactly
  the state the planner proved.
- **A typed entry point is not in the list.** #1449: a tool that is not
  centre-cutting goes straight down only a hole a drilling operation ahead
  proves open, not one that rides the user's word. `predrilled_typed::with_typed`
  adds the typed hole afterwards; the staged list is the pre-typed one.
- **A proved hole is open over the tool's disc plus the clearance ring**,
  so a descent within the ring of the centre has its whole disc in the
  proved air. Fail-closed: empty list, unreadable move, rapid or non-descent
  all keep the conviction.
- **Yawed paths stage nothing.** The path is transformed after planning
  while staged centres are pre-transform, so under yaw nothing is staged
  and the convictions stand (fail-closed).
- **The rim descents are read, but the planner's own sliver is not
  convicted.** The old planner also makes straight axial descents at the
  pocket's rim - in the test world at the corner tangent X8 Y-8, one per
  level (Z22 to 16, Z18 to 12). The law reads standing material under
  those footprints, and the hole's acquit reads the staged holes only.
  But the Zigzag rows end 0.01 mm short of the wall, so the wall pass's
  dive at its start stands on a sliver of at most 0.0142 mm that no row
  reached (`FEED_RIM_MARGIN` in `thin_stock.rs` exempts it - the pre-check
  measured 0.040 mm2 of it, all beyond R - 0.02, in the test world). A
  rim descent into real standing stock is still refused: the job of
  #7469 stands 3.60 mm2 at this margin and is refused at the same place.
  The old planner is out of this issue's scope; the correct toolpath (no
  rim plunges) is the new planner's work, and #7469 stays open for it.

Each permission has a test:
`thin_stock.rs a_face_mill_plunge_into_air_is_clean` (air),
`thin_stock.rs a_feed_plunge_into_prism_stock_is_read_against_the_whole_stock`
(cleared = already-cut),
`prior_center_cut_tests.rs a_center_cut_plunge_down_a_hole_the_prior_cleared_is_acquitted`
(cleared), `prior_reread_tests.rs a_plunge_down_a_proved_hole_stands_down_and_anywhere_else_stands`
(proved hole), and the predrilled_entry suite keeps main's drill-proved
entry test (`not_centre_cutting.rs
a_tool_that_is_not_centre_cutting_plunges_down_a_drilled_hole_and_posts`):
the Zigzag Pocket with the proved hole posts end to end - the hole's
acquit stands the centre descents down, and the rim descents find only
the planner's sliver, which `FEED_RIM_MARGIN` exempts. This test is also
the pin the pre-check asked for: with the rim margin removed it goes red
again (measured: 27 of 27 Zigzag pockets refused).

Mutation row (the whole-stock read is really read): with `thin_stock.rs`'
sample guard mutated from `if rapid && !ts.missed.is_some_and(...)` to
`if !ts.missed.is_some_and(...)` (feed descents read the missed zone
only), `cargo test -p camcraft-sim --test reach_laws thin_stock` turns
exactly one test red - `a_feed_plunge_into_prism_stock_is_read_against_the_whole_stock`
(`left: []`, `right: [CenterCutPlunge { at: 0 }]`, exit 101) - and the
other seven stay green. The mutation was reverted; the suite is green
again on the real head.

The no-drill and typed contracts are main's, unchanged: the planner is
unchanged (the helix still serves the entry, no straight plunge at the
centre) and the programs post
(`without_the_drill_a_tool_that_is_not_centre_cutting_never_plunges`,
`a_tool_that_cannot_cut_at_its_centre_keeps_the_asked_helix_over_a_typed_hole`).
The draft head had changed these three tests to expect a refusal, on the
reading that the rim descents go "straight down into standing stock";
that stock is the planner's 0.014 mm sliver, and the refusal was false
(the pre-check, comment 8084526389). With `FEED_RIM_MARGIN` the three tests
are back to their base state and post, and the issue's job - a real
plunge into standing stock - is refused as before.

**Pre-read repairs (author's decisions before the one push).** A pre-read
of the draft head (comment 8083218094) named six points; each was taken
in the tree before the push, each fail-closed:

- **The proved-holes staging is gated on the sure grid.** All four
  generate arms staged the holes from `verify_prior.get()` (the
  center-sampled grid), which succeeds on a carried stock too - while the
  documented policy (#7236, `prior_reread.rs`) says an unjudged plunge
  over carried stock is never clean. The staging condition at every arm
  is now `yaw_ctx.is_none() && verify_prior.sure().is_some()`: no sure
  grid, no staged holes, the convictions stand.
- **The holes acquittal reads only a straight axial feed descent.**
  `acquit_plunges_in_proved_holes` gains the law's own axiality guard
  (`m.arc.is_none()` and the lateral offset within `Z_TOL`), as the
  thin-stock law and the prior acquittal already read: an arc or a
  leaning descent is no plunge the proof spoke to, and it keeps its
  conviction.
- **A Slot with a curve or a round floor stages nothing.** The Slot arm
  staged holes its read path never reads (`slot_round` keeps its own
  entry), so the staging is gated on `curve.is_none() &&
  *floor_radius <= 0.0` (a NaN floor radius reads false: fail-closed).
- **The 400-line law.** `acquit_center_cut_by_prior` and its five pins
  moved out of `prior.rs`/`prior_tests.rs` (both back to their base
  state) into the new modules `prior_center_cut.rs` and
  `prior_center_cut_tests.rs`; `plunge_named`/`op_entry` moved out of
  `first_traverse_live.rs` (447 lines at the draft head) into the new
  `plunge_text.rs`. The re-export paths (`verify::acquit_center_cut_by_prior`,
  `operation::plunge_named`) are unchanged, so no call site moved.
- **The UI card's advice names what helps.** `causes_words.rs` advised
  "use a ramp or a helix entry, or a centre-cutting tool" for
  `CenterCutPlunge`; since this issue's own law convicts a Helix or Ramp
  entry's first level too, the advice is now "use a centre-cutting tool,
  or a pre-drilled hole". No test pinned the old string.
- **The thin-stock proof is main's own pins, run at this head.** The
  coordinator's check (ORDER 187490): a job in the #5681 thin-stock zone
  that main refuses with `CenterCutPlunge` must still be refused here.
  Those jobs already exist and this PR does not touch them
  (`air_stock_tests.rs the_post_gate_convicts_a_footprint_only_air_entry_through_the_skirt`
  and `..._offset2d_entry_through_the_flange`, both `blocks_post`); they
  are run at the head and named in the PR's evidence rows. No earlier op
  and no Drill stand behind either job, so neither new acquittal can
  fire on them.

**Pre-push blocker repair (ORDER 188191; the measured pre-check,
comment 8084526389).** The whole-stock feed read convicted the planner's
own wall hand-off sliver: a Zigzag Pocket's rows end 0.01 mm short of the
wall, the wall pass dives 0.0141 mm from the row's end, and at
R - 0.01 mm the law found the sliver and refused 27 of 27 Zigzag Pocket
jobs that main posts. The repair, taken as measured:

- **`FEED_RIM_MARGIN` (0.02 mm) on the feed descent's disc read**
  (`thin_stock.rs`): the descent's radius is
  `R - max(tightened(gouge_tol), 0.02)`, never wider than the rapid's
  read, so the feed law only loosens. The margin is wider than the
  planner's wall margin diagonal (0.0142 mm); a real plunge keeps far
  more metal than the margin removes (the job of #7469: 3.60 mm2, still
  refused at the same place; `reach_laws thin_stock` 8 of 8).
- **The three tests are back to their base state** (two in
  `not_centre_cutting.rs`, one in `typed.rs`): the restored
  `a_tool_that_is_not_centre_cutting_plunges_down_a_drilled_hole_and_posts`
  is the pin that a Zigzag Pocket with a proved hole posts; with the
  margin removed it goes red again (measured both ways by the pre-check).
- **A second tool diameter in the pin is not covered** (the pre-check's
  suggestion): the predrilled world's drills are DR-0400/DR-0600, and a
  Ø6 non-CC mill needs a wider proved hole than the world has. The CLI
  fixture covers the Ø8 refusal direction. Recorded here, not taken.
- **The stamp test's final block turned with the law**
  (`stamp_7469.rs`): its world is a plain Zigzag Pocket whose only
  metal at the wall hand-off dive is the planner's sliver - one of the
  27 the ORDER names. It expected the law to refuse that world; with
  the margin the world posts, which is the ordered behaviour. The block
  now pins the regenerated world posting with the stale verdict cleared.
  The refusal direction on metal wider than the margin stays pinned by
  the CLI fixture (`non_cc_plunge_7469`) and the new sim pin
  (`reach_laws thin_stock`), both green on the final tree. No parameter
  knob of that world shape leaves metal wider than the margin at a
  dive: the rows clear everything the disc reaches, and a ridge left by
  a stepover wider than the diameter only touches the disc tangentially,
  inside the margin.
- **SHOULD-FIX from the same pre-check, recorded:** a tilted operation's
  job is not read by this law (main has it too) - that is #9159, named
  in the PR body under "What remains". And no app-level pin holds the
  two acquittals individually (each hides the loss of the other); the
  row that would hold the first (a Waterline Pocket with a
  centre-cutting tool ahead, then a Zigzag Pocket with Stock to leave
  0.5 and the other tool) is recorded here for a follow-up, not taken
  before the push. Since #9224 one of the two is held: the pin
  `on_its_own_stock_the_narrowest_proved_hole_posts_by_the_staged_hole_alone`
  (`predrilled_entry/carried_gate.rs`) is red when the acquittal in a
  proved hole is lost. The first one, the acquittal by the program
  ahead (`acquit_center_cut_by_prior`), still has no app-level pin.

**Review repair (ORDER 189089, corrected by ORDER 189415).** The review
of the draft head named four points; the fix set below was taken in the
tree before the second push, each one fail-closed:

- **The proved-holes staging is behind one strict gate in all four
  arms** (`generate.rs`, helper `proved_holes_stageable`): the condition
  is `!holes.is_empty() && yaw.is_none() && prior.sure().is_some()`, and
  the cheap conditions run first so a job with no proved hole never pays
  the sure grid read. The Pocket arm had staged on `yaw_ctx.is_none()`
  alone - a carried stock has no sure grid (#7236), so its holes were
  staged and its acquittals could stand down a plunge that main refuses.
  With the gate in all four arms (Pocket, Adaptive2D, Pocket3D, Slot), a
  carried stock stages nothing and every conviction stands as on `main`.
  **The cost is named in the changelog line and the PR body** (ORDER
  189415): on a carried stock, a plunge down a hole that the SAME setup
  drilled is refused. The gate was option 1 of the review pre-read's three
  (comment 8086185116): fail closed now, and the follow-up issue (filed
  with this PR) carries option 2 - the proof reads only same-setup
  drills (`ahead_of` filters same-setup), so a later change can relax
  the gate on that record alone.
- **The thin-stock read is split by zone** (`thin_stock.rs`): the missed
  zone (#5681) is judged with the rapid's own disc `d` - main's disc and
  main's verdict, no rim margin - for rapid and feed alike; the prism
  footprint is judged with the feed's margin disc (`FEED_RIM_MARGIN`).
  Two footprint calls, one per zone: filtering one call's samples by
  zone would move the rim-sliver pin's geometry. With no missed zone the
  read is the prism footprint alone, and the rapid's verdicts stay byte
  identical to `main`. The margin is the prism footprint's alone.
- **The acquittals stop at the missed zone** (`prior_center_cut.rs` new
  `MissedZone`, threaded through `prior_reread.rs`): a dive or a proved
  hole whose own footprint (`MissedZone::blocks`, the rapid's disc)
  touches the missed zone keeps its conviction - the zone keeps `main`'s
  disc and its verdict on the zone. A plunge into a flange in a hole
  drilled ahead is therefore refused (ORDER 189415 pin; the pin keeps
  its historical name). Three new pins:
  `reach_laws thin_stock the_missed_zone_keeps_main_s_disc_and_a_disc_away_from_it_stays_clean`
  (the zone read and the prism read, both directions),
  `prior_center_cut_tests a_dive_standing_on_the_missed_zone_keeps_its_conviction`,
  `prior_reread_tests a_plunge_into_a_flange_in_a_hole_drilled_ahead_is_refused_as_on_main`.
- **The refusal text names what helps** (`warning_text.rs`,
  `plunge_text.rs`): the CenterCutPlunge text now ends "use a ramp or
  helix entry, a centre-cutting tool, or a pre-drilled hole", and the
  Helix/Ramp branches read "the Helix entry does not remove this
  plunge: a centre-cutting tool permits it" - a helix does not make a
  non-centre-cutting plunge safe, the tool or the hole does. The MCP pin
  and the CLI fixture (`non_cc_plunge_7469`) follow the new text.
- **The shape statement is the measured one** (ORDER 189415 correction
  of ORDER 189089 item 4): round Zigzag pockets DO post (4 of 4
  measured); turned squares and triangles are often refused. The review
  pre-read's rows (comment 8086185116) are the evidence: 0 unsafe jobs; all 17
  post-repair refusals are Zigzag; Waterline 0 refused. The PR body
  carries this statement, not a claim that all pockets refuse.

**The carried-stock world test was built, measured, and removed.** The
review's blocker (a Zigzag Pocket on carried stock with a Drill ahead
staging its holes) was built as a world fixture
(`carried_predrilled_pocket.rs`, DR-0900 drill + EM-0800-4FL - the very
tool of #7469; the EM-0400-4FL of an earlier pre-read does not exist
in the catalog). Two measurements killed it:

- The reseat does fire - the entry lands at (30.00, 31.01), inside the
  proved hole - but the Zigzag entry descent is **lateral** (one move
  spans dx = 2.0), so law (d4)'s axial test (`arc.is_none()` and the
  lateral offset within `cx.z_tol`, `thin_stock.rs`) never fires on it:
  the descent is not read as a plunge at all.
- The width rule keeps the fixture from mattering even if it were axial:
  `proved_holes` requires `h.radius >= tool_r + CLEARANCE` (0.1), so a
  re-seated plunge's disc (radius tool_r - 0.02) stands strictly inside
  the proved hole - no metal under the disc, no conviction, and the
  strict gate would be a no-op for it.

The world test cannot exercise the gate, so it was removed with its
`files_c.rs` registration instead of pinning nothing. The review
pre-read's measured rows (comment 8086185116) stay the carried-stock
evidence. No unit pin held the strict gate (#9224: with
`prior.sure().is_some()` taken out of `proved_holes_stageable`, each
test stayed green). The pins of #9224 hold it now, in
`crates/app/tests/predrilled_entry/carried_gate.rs`, on the job of the
review of #9154 (Setup1 drills, Setup2 takes the stock, drills the Ø6
hole and cuts the pocket with the Ø4 end mill `EM-0400-NC`, which goes
straight down the hole, so law (d4) reads it):
`on_a_carried_stock_the_plunge_down_a_hole_of_the_same_setup_is_refused`
(Zigzag and Waterline Pocket), `the_adaptive_arm_holds_the_same_gate`
and `the_slot_arm_holds_the_same_gate` go red when the gate is open, and
`on_its_own_stock_the_narrowest_proved_hole_posts_by_the_staged_hole_alone`
goes red when it is shut. `docs/decisions/9224-carried-stock-gate-pins.md` has the
arm that no pin reaches. The deviation from that earlier pre-read's proposal (the
catalog has no EM-0400-4FL; the built fixture used DR-0900 + EM-0800-4FL)
is recorded here so the removal reads as measured, not skipped.

**The last push before the gate (ORDER 190622; the pre-read of comment
8088071786).** Two items, and nothing else:

- **The agent ids are replaced by roles and comment references** (rule
  **No agent ids in documents**): the rim-sliver pin's doc comment in
  `thin_stock.rs` and the eleven occurrences in this file now name the
  pre-check (comment 8084526389), the review pre-read (comment
  8086185116) or an earlier pre-read. No agent id remains in a
  repository file of this branch.
- **`acquit_center_cut_by_prior` reads `m.arc.is_none()`**: a full-turn
  helix ends at the XY it started from, so its endpoints read as an axial
  descent; the acquittal did not re-read it. The plunge law convicts
  straight descents only, so an arc move keeps its conviction. Measured
  first, per the order: the new pin
  `a_full_turn_arc_keeps_its_conviction` (a plunge whose second move is
  a full-turn arc, tip Z 16 over the pocket floor Z 15 that an earlier
  op cleared, tool_r 2.0) was RED without the guard - `left: []`, the
  arc was acquitted today - and GREEN with it (7 passed / 0 failed).
- **The heavy step restarts on the new head** (ORDER 190622): the run on
  e1e486c was stopped when this push moved the head.

Dropped by "Nothing else" (ORDER 190622): the raw G-code verification
text of `nc_sim/entry.rs:67` (a note of the pre-read, outside this
issue's scope) and the entry-branch text of `plunge_text.rs` (the author
reply of comment 8087818079: the branch sentence is entry-specific, the
same message names all three remedies in `warning_text.rs`, and the text
syncs with #9201; the head does not move for it).

**The text repair of the zone refusal (ORDER 190821; the probe of
comment 8088438460).** The probe measured what the zone's touch alone
does not ask: whether metal stands above the tip. Over a column edge
with a low flange below the tip, `main` finds no metal and posts, while
this head keeps the conviction and refuses. The coordinator's answer:
no code change - the strict answer stays, and the comments and this
file say the truth: the plunge is refused although `main` posts it. The
block reads the zone's touch alone; the probe's metal-above-the-tip
read is not taken here and is added to the follow-up issue (#9201). The
pin's name keeps its historical wording
(`a_plunge_into_a_flange_in_a_hole_drilled_ahead_is_refused_as_on_main`);
its comment carries the accurate text.
