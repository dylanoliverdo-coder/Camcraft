# docs/decisions/9721-block-contact-class

## #9721 - The block selection reads the whole contact class of the vise

**What was decided.** The seat check reads a block against the vise as one
contact class: the rotated footprint of its eight corners (`block_spans`,
#9669) against the finite steel of the jaws and its height interval against
the height of the vise.

- `jaw` is the overlap of the footprint with the finite jaw bands
  `[face - jaw_body_depth, face]` and `[face, face + jaw_body_depth]` on both
  jaw faces, clamped to the band: `into(band) = band.1.min(hi) - band.0.max(lo)`,
  clamped at 0. A block that only straddles the back face says how far it
  stands in (2 mm for the probe of #9721), not how far its far edge reaches.
  The reading is valid only while the block's Z interval meets
  `[0, jaw_height]`: a block above the jaw top stands over the vise, not in
  it.
- A block stays in the reading while `along && meets && (in_steel || stands ||
  carries)`: the rotated along span reaches the vise mesh; `meets` - its Z
  interval meets `[0, jaw_top]` (#9733: the question is whether the range
  meets the vise, not where the range starts); and it reaches a jaw steel
  band with its Z interval inside the jaw height (`in_steel`), the opening
  (`stands`), or stock over its footprint (`carries`, #9674).
- `between` gains a `jaw_top` parameter. `seat_check_facts` passes the height
  of the vise's own jaw, `p.jaw_height`, and `soft::shims_between` passes the
  higher of that and the top of the soft-jaw steel: a soft jaw is taller than the vise's
  own jaw, and a block that reaches into it above the vise jaw top is still
  in the vise.
- The BLOCKER 3 stopgap of #9669 in `seat_check_vise.rs` (the centre rule
  kept until #9674 gave the plain vise its full answer) is removed with its
  test rewritten to the full answer: the four rows give named in-jaw holds at
  the finite-band depths (25.000, 25.000, 63.000, 73.000), the post is
  refused, and the part keeps its own height reading.
- `foot_spans` (#9674's four-corner helper) is dropped: `block_spans` is the
  one footprint rule, shared by the selection, the soft path's retain and
  `out_of_place`. `highest` keeps its `carries` filter (#9674): a block that
  only stands in a jaw says nothing of the height of the part.
- The parallels arm is main's, unchanged. `beyond()` keeps its unrotated
  length: it is called only for `Kind::Bars`, whose rails are axis-aligned by
  construction - the pre-check's note on `seat_check_soft.rs:175-179` is
  validated against the merged tree: the block reads there use the rotated
  `block_spans`.

**Why.** The pre-check of the PR (comment 8162215992) reproduced two missed
holds and two false holds on both built-in vises: a block straddling the back
face of a jaw and a rotated block reaching the jaw from its end passed
silently, while a rotated block clear of the entire vise mesh and a block
above the jaw top were falsely held. #9733 reported the opposite boundary: a
block that stands on the table and reaches up into the vise was dropped
because its bottom is not over `-base_height` (exactly -69 fails `>`), so its
steel stands in the soft jaw with no finding. The ordered refit asks for the
whole contact class - finite jaw-volume overlap using the rotated block
footprint and its height interval, preserving non-carrier exclusion from the
part-height reading - with intersecting and disjoint controls at the back
faces, ends and vertical boundaries. The probe of the pre-check is pinned as
`probe9721_geometry_boundaries` (16 rows, both vises, both signs), and the
three silent rows of #9733 are pinned upright and upside down with the
fully-under exclusion.

**What was considered and dropped.**

- The unclamped far-edge reading of #9674 (the chosen far edge must stay
  inside the jaw's back boundary). Dropped: it rejects a block that straddles
  the back face, and where it reads, an unclamped penetration would report
  82.200 mm for a block that stands 2 mm in - the pre-check describes the
  expected reading as the 2 mm overlap.
- Retention by opening overlap only (main's `stands`). Dropped: it misses a
  row that stands wholly inside the steel band (the Y30 row of the #9674
  table) and the back-face probe.
- Retention by `carries` only for a block with no steel contact. Dropped: the
  soft-jaw rows of #9669 (a block wholly in the soft jaw, no stock over it)
  must stay in the reading for `out_of_place` to name them.
- Main's `level` gate for blocks (`zsel > -base_height`). Dropped: that lower
  bound is exactly the #9733 omission; `meets` replaces it for blocks, and
  the fully-under exclusion (`ztop > TOL`) keeps a block that carries nothing
  out. Amended by the review of this branch (BLOCKER 1): `meets` has two
  branches - the #9733 form above, and, for a block that carries stock, the
  bars' own reach (`zbot > -base_height && zbot < jaw_height + the stock's
  height`). Stock drawn with its top at or under the vise floor still stands
  over the block, and the seat then refuses the job by number ("15.000/20.000/
  50.000 mm off its floor", pinned by number) instead of dropping the block;
  a block 75 mm under stays out, as on main.
- Z interval against `[0, jaw_height]` only, with no `jaw_top`. Dropped: a
  block above the vise jaw top but within the soft jaw's steel would go
  silent - a regression against main, which keeps it and `out_of_place` names
  it.

**Expectation changes, recorded.** Two expectations in
`block_in_plain_vise.rs` move with the clamped reading, both for the Y30 row
(the footprint spans 26 to 34, the band starts at 22): the table row and the
taller-block test read 8.000 mm, not 12.000 mm. This is the ordered finite
band semantics of the refit, not a loosened check: the old number measured
past the back of the jaw.

**Found by the first gate run on this branch, fixed before the push.** The
first compile-clean run of the three test binaries failed three tests, all in
`block_in_plain_vise.rs`, and the probe caught both causes:

- The selection gated the block out with `stands` inside the along-jaw check
  (`inside = stands && X-span`), while the decision above keeps the across
  position as one of the three readings of `keep`, not a gate of its own. A
  block that lies wholly past the outer jaw face (`stands` false) was dropped
  even with `in_steel` true: the back-face rows of the probe (2.000 mm on both
  vises), the Y30 table row and the taller-block test all read empty. Fixed:
  `inside` is the along-jaw (X-span) check alone, as this file decided from
  the start. Every row that passed before keeps its retention (all soft-jaw
  rows have `stands` true or are excluded by `meets`; `rotated_clear_end`
  stays out by the X-span check), so only the three failing rows change.
- The probe's `above_jaw` rows deliberately stack a block above the jaw top,
  which lifts the fixture top (45.450) above the drill clearance the fixture
  used (45.000); an unrelated post law (a rapid that starts under the fixture
  top) then refused the post and the row read a mismatch. The fixture
  clearance in `block_in_plain_vise.rs` moves to `TALL + 45` so the post
  answers for the seat check alone. No assertion of the probe or of the other
  tests changes; the seat-check readings are untouched.

**The rework of the two reviews of this branch (ORDER of the coordinator),
one rule each.** The seat never makes a job that posts where it was held
before with a block in another place:

- `steps` never moves a block that carries nothing (BLOCKER 2): an
  upside-down block has no plan of its own, its origin stands over the part,
  and a `Move` step would drive its steel into the vise base. The pin: no
  `Step::Move` for the block, the seat still applies, and the job ends clean.
- A block that stands in a jaw steel refuses the seat (point 5): no step
  moves the steel out of the jaw, so the refusal "stand the block between the
  jaws" wins over a seat error and `seats()` is false.
- A block that carries nothing says nothing of its floor (SHOULD-FIX): the
  loose filter reads `(carries && over off the floor) || across bars`, so a
  stop that stands beside the stock is no finding.
- The across span of a block is cut to the X range of the vise before it is
  read (SHOULD-FIX, `block_across_within`): a slanted block that lies past
  the end of the vise says nothing of the jaw steel where no corner of its
  footprint stands. The soft path cuts to the vise and to each soft jaw the
  same way. Pinned: a 30 x 8 block turned 45 degrees, 10 mm past the end of
  the vise, reads no finding at Y15 and "3.657 mm in a jaw" at Y30, on both
  vises.
- The nest is read in the jaw's own frame (point 3): the direction test of
  the review pins it - a nest x 0 to 20 of each jaw, cut through, and a
  10 x 8 block at X+10 and X-10 at Y+28 and Y-28: the blocks in the nests
  give no finding, the blocks at the other ends are held with "10.000 mm in
  the soft jaw". The code was already right; the test is new.
**The page's word for a block in a jaw steel, recorded.** The not-judged line of the
vise card (#9496) stands where the seat check has none of its own word. Point 5 above
gave the seat check its own word for a block that stands in a jaw steel, so the
`a_block_in_a_jaw_takes_the_good_words_away` test of `vise_card_grips_tests.rs` moves
with it, and this is the only expectation of another PR that the rework changes: the
block in the jaw now answers the page through the seat check's refusal row ("stand the
block between the jaws", on the Workholding lines of the setup page, naming the vise
and the block), and the not-judged line is gone for it - the card's own rule. The
clear block on the vise floor and clear of the jaws keeps its good words and gives no
refusal. Nothing is loosened: the test still holds no good word on the hold, still
holds the clash warning of the placement dialog and still holds "moved to the stock".

**The rework of the two counted reviews of this head (6543779678 and
6543954881), on the decision of the coordinator (comment 8183665686).**
Both reviews agree that the missed holds of #9674 and #9733 are repaired,
and both refuse right jobs that `main` posts. Five BLOCKERs between them,
two of them the same class; the decision gives three rules on the code the
reviewers tried, a pin list and a measure, and one push.

- **A touch is not steel in steel, on each of the three axes** (BLOCKER
  5085078344, with the probe of its reproduction: the top exact touch of
  the 6 in vise held at 3 of 6 stock heights, and in 0.1 mm steps over
  ±200 mm 1,580 of 4,001 heights of that vise and 240 of 4,001 of the
  125 mm vise round to just under the top; the end held at 0.01 mm in in
  all 16 rows and at exact touch in 6 of 8; the same job refused with the
  vise at Z84 and posted with it at Z-15, so the answer changed with the
  height). The first reviewer found the same missing tolerance at the top
  alone (5084935719: 5 of 100 heights held on the 125 mm vise, a block
  that only touches reads "stands 10.000 mm in a jaw"). `beside` is the
  along overlap over `TOL`, and `in_steel` asks `TOL` on all three axes:
  across it at the two faces of the band (`deep_lo`/`deep_hi`), at its top
  (`jaw_height - zbot`) and at its bottom (`ztop`). The depth in the text
  stays that of the axis it names, the across depth of the band. The base
  is the tried code of 5085078344.
- **Only a block that stands in the opening of the jaws and has the stock
  on it carries the part** (BLOCKER 5085078356: a T-shaped stock with a
  30 x 8 x 10 support on the top of each jaw - `main` posts and the seat
  button says it stands at its stock already, while this head held
  "44.450 mm over the block" and its offered seat raised the vise into
  the stock; BLOCKER 5084935699 of the first reviewer is the same class:
  packing under the overhang of a stepped part, with its four-row table).
  `stands` is read first and `carries` asks it: a packing on the jaw top,
  a support under an overhang or a packing on the bed clear behind the jaw
  never sets the floor, the height steps, the offered seat or the saved
  word. The base is the tried code of 5085078356. The first reviewer
  tried the carries line and the top-face tolerance together in its own
  tree: the right jobs post again, the 27 tests of `f0_block_in` stay
  green, and no block in a jaw is without a finding in its 1650 random
  pose readings.
- **The saved word of the hang keys on the carriers alone** (SHOULD-FIX
  5084935728: a file saved on `main` with a stop beside a hanging part
  opens and posts there, and is refused on this head without the fix).
  The key of `hang` and its steel take `shims.iter().filter(|t| t.carries)`,
  so a stop that lies beside the part no longer changes the saved word.
  The decision folds this SHOULD-FIX into the one push instead of a
  follow-up issue.
- **The soft path reads each jaw with its own range** (SHOULD-FIX
  5085078370: the joined span read the steel beside the vise as steel
  beside a shorter soft jaw - 6.435 and 4.157 mm held where the true
  depth is none, 14.157 where it is 1.657). Each soft jaw cuts the block
  to its own along range (`block_across_within`) and the reading keeps the
  largest true depth. The bars keep their one constant span, so their
  reading is what it was.
- **The two red tests of the app lib, as decided in comment 8182385072**
  (BLOCKER 5085078363 and the second BLOCKER of 6543779678; the file came
  with #9496). Both tests expect the hold now by its text: the vise, the
  block, the 35.000 mm and "stand the block between the jaws". While a
  block stands in a jaw the finding carries no height step - the refusal
  arm of the point 5 above wins, and the jaws cannot close after the step
  either; first the block, then the height. `found.is_empty()` stays for
  the "the bed" row. The gate record of this head has the whole app lib
  step, not a filter.
- **The pins of the decision.** `packing_beside_the_opening.rs` carries
  the T-shaped stock rows: packing on the jaw top, packing on the bed
  behind the jaw, a support on each jaw, on both vises, each with the
  offered seat pressed - no finding and the seat refuses ("stands at
  its stock already"). The rows pin the seat alone, not a post; the
  reason and the ways out weighed are in the re-run record below. The
  deep-jaw control
  (12 x 10 x 15 at Y-58 on the 6 in vise, really in the steel) is
  refused with its true reason, "10.000 mm in a jaw", and the post. A
  touch at the end (δ 0) and at the top, at 100 heights on both vises, is
  held 0 of 100 times, and the post rows at the rounding heights (the
  vise at Z84 and at Z-15) post M30; 0.1 mm in is still held, "8.000 mm
  in a jaw", and the post is refused. The UI line keeps its pin:
  `a_block_in_the_bed_keeps_the_not_judged_line` (SHOULD-FIX 5085078374,
  NIT 5084935731) - a block beside the stock, 5 mm in the bed and clear
  of the jaws, shows "The hold is not judged: ... stands in a jaw or in
  the bed of the vise." (Replaced below: a block in the bed is a hold now.)
- **The NITs of 5085078381 and of 5084935739.** The comment of
  `in_the_seat` says now that this PR is the full answer of #9674 and
  only the page facts call the function; `seat_check_shims.rs` ends with
  a newline again; the doc of `ViseFact::sunk` says that the
  seat check holds such a block, instead of the old silence of #9674; and "Its one
  caller" above is corrected to the two callers.

**Found by the pin re-run, fixed before the push.** The first run of
`f0_packing_beside_the_opening` passed the touch rows and the deep-jaw
control and failed the T rows on their post assertion: the T document
holds the T mesh as its only model and its stock source, unmarked, so
the model is judged as the finished part and the probe drilling is a
cut below it - "gouge: program cuts below the model ... reached by
Drill1". That verdict is the stock sim's own (`posting_sim.rs`,
`stock_sim.rs`; neither is in this diff), so the same drilling document
is refused on `main` as here: the assertion asked for a post that was
never true of a drilling document over the single T model, on either
head. Three ways out were weighed. The marked-casting pattern of
`stock_source_verdict.rs` needs a separate finished-part mesh with the
hole already in it (the passing test bores to `FLOOR` against a `part`
whose floor the bore stops at, and 5 mm deeper gouges); the T rows
would need a hand-built T with a drilled flange, and the cell verdict
sits on that mesh's exact hole. Marking the T and judging the job
against an unrelated model was dropped: the verdict would judge the
job against the wrong part. A zero-op document cannot stand in either
place: the post refuses "no operations to post" (`active_program.rs`).
So the rows pin the seat alone - no finding and the seat refuses, which
is what the decision's pin list asks ("with the offered seat pressed").
The measure is untouched: the right jobs that post on `main` are still
pinned - the touch job (the Box-stock repro of 5085078344, "main
posts") posts with M30 at the rounding heights Z84 and Z-15, and the
deep-jaw control refuses with its true reason, "10.000 mm in a jaw".
This is a fixture corrected to the truth of both heads, not a loosened
check: no behaviour assertion of the seat fix moves.

**Deferred, recorded.** The size of `seat_check_vise.rs` (435 lines on
this head, 427 at the reviewed head) and of `seat_check_soft.rs` (432,
was 411) against the 400-line law (NIT 5085078381; `main` carries 400 and
399): the decision's one-push list has no split, and a split is a separate
mechanical change. The measure of the decision
("a random list of right jobs of `main` with one block: none is refused
here that posts there, except where the block is really in the steel")
runs in the delta reviews and the wide run that the coordinator dispatches
after this push; the gate record of this push carries the whole app lib
step and the pin suites named above.

**A block in the bed of the vise is a hold (decision 8193938045, after the
audit 8193873066).** The audit found jobs with a block drawn in the bed that
`main` refuses and the head `f3fcd3bbdb` posts, and in one of them the cutter
goes into the real block: on the machine it stands on the floor, 5 mm higher
than it is drawn. `main` held them by luck, with the words of a soft jaw that
the block does not touch, and it posted most jobs of the class.

- **The rule.** A block that shares more than `TOL` with the bed on each axis
  of the vise is a hold: "the block 'B' stands 5.000 mm in the bed of the
  vise". The bed is the steel from the floor down to the table, as the vise
  is drawn. The depth is the height of the block between the two, read only
  where the block is over the bed, so a turned, a leaning or an overhanging
  block says what is true.
- **One place.** `seat_check_bed::judge` asks it for each vise and each block
  of a setup, after the seat was judged. Plain jaws, soft jaws, a vise with no
  stock, a tilted vise and a stock that cannot be read all get the same
  answer. A check in the plain path and one in the soft path would have left
  their early returns open.
- **The seat.** The words join the hold that the vise has, else they are one
  of their own. A seat whose steps take the block out of the bed is still
  offered: the block that carries the part and is drawn low, and a vise that
  stands too high over a stop. Each other seat is refused, "lift the block out
  of the bed of the vise", and the word that the part hangs does not cover it.
- **A grip step.** The frame of such a vise is on its step, and the floor is
  lower. A stop on that floor is right. The step itself is steel of the jaw
  and is not read here.
- **Dropped**: to keep the hold in the soft path only (it leaves the jobs that
  `main` posts too), and to ask the drawn meshes, as `ViseFact::sunk` does
  (its contact is 0.05 mm, it gives no depth, and it reads only the steel
  between the jaws).

**Expectation changes of this rule, recorded.** Each goes from silent to held:

- `no_good_word_with_a_block_in_the_steel_of_the_vise` (the row of the bed) and
  `a_block_in_the_bed_keeps_the_not_judged_line`, both named in the decision.
  The second is now `a_block_in_the_bed_has_the_words_of_the_seat_check`. The
  not-judged line keeps a pin of its own, with steel of a file.
- `what_shared_a_space_before_stops_nothing` raised a part over a block in the
  side of the bed. The seat check now stops that raise, by the name of the
  block. The test keeps its rule with steel of a file, which the seat check
  does not judge, and has the block as its second row.
- The controls "fully under the vise floor" of the two #9733 tests, and the row
  75 mm under of `the_low_block_rows_match_main_by_number`, stood inside the
  bed. The row is held now, with its depth. The controls stand against the
  underside of the vise, and a row 95 mm under is clear.

**Measured.** 1,800 random jobs with one more block: three vises, no, one or
two soft jaws, blocks turned and leaning, a contour or a hole. A separate
calculation with separating axes says which steel the block is in. `main` is
`2ba598f1c9`; the old head has it merged in.

| Block | Jobs | `main` posts | old head posts | this head posts |
|---|---|---|---|---|
| in the bed only | 393 | 274 | 274 | 0 |
| in the bed and in a jaw | 385 | 129 | 0 | 0 |
| in a jaw only | 453 | 111 | 0 | 0 |
| clear of all steel | 569 | 472 | 480 | 480 |

Of the jobs that `main` refuses, 12 post here, all clear of all steel. Of the
jobs in the bed that `main` refuses, 6 posted on the old head, and none does
now. Four clear jobs that `main` posts are held, on the old head too: three
have packing on the jaw top that reaches over the opening (#9896, row 2), and
one has a leaning block over the jaw.

**Taken in from the reviews of `f3fcd3bbdb`.** The pin that each soft jaw is
read by its own range along the vise, with the two freed jobs of the reviews;
and the touch at the face of the opening and at the end of the vise (`stands`
and the along gate ask more than `TOL`, comment 8193583165). The other
findings stay in #9896. The tests `block_in_plain_vise.rs` and
`block_in_soft_jaw.rs` are over 400 lines too, and are deferred with the two
source files above.

## #9721 - One function gives the steel of a jaw, with its step and its lip

**What was decided (coordinator decision 8199278133, after the audit
8199224883).** The audit found a block in the jaw under a grip step that has no
finding, and the cutter goes into the real block. The frame of such a vise is on
its step. The check read the jaw from there up to `jaw_height`, so it missed the
steel under the step and read 17 mm of air over the jaw.

- **The rule.** `seat_check_jaw::steel` gives the steel of the two jaws in the
  frame of the vise: the body from the frame up to `vise_grip::jaw_reach`; under a
  grip step from `-seat_height()` up to 0, with the face `grip_width` further in.
  `shims::between` (the plain vise) and `soft::out_of_place` (soft jaws) both read
  it, and neither has heights of its own.
- **The dovetail lip is in it too.** The decision does not name it. It is steel of
  the jaw over its top, and the random jobs found the same silence there: a block
  that stands only in the lip posted in 14 of 14 jobs, on `main` too.
- **Soft jaws under the frame.** A soft jaw that is drawn down past the step is
  steel there, so the height range of the blocks that are read goes down to it.
- **A leaning block** is read by its steel in the selection, not by its box. This
  ends the last row of #9896 for a block that stands clear beside a jaw. One that
  reaches between the jaws of a vise with soft jaws keeps the reading of `main`, by
  its box: it holds more.
- **Dropped**: a second reading in each path (the two would differ again), and the
  steel reading for each leaning block in the soft path (it lets jobs of `main` go).

**Measured.** 3,000 random jobs, one block more in each, round seven vises: three
with no step, four with one; no, one or two soft jaws; blocks turned, upside down
and leaning. A separate calculation with separating axes says where the block is.
`main` is the source of `266c5b5864`; the old head is `334634629b`.

| Block | Jobs | `main` posts | old head posts | this head posts |
|---|---|---|---|---|
| only under the step | 126 | 103 | 95 | 0 |
| only in the lip | 14 | 14 | 14 | 0 |
| other steel of a jaw or a soft jaw | 1269 | 870 | 0 | 0 |
| in the bed, or in the bed and a jaw | 131 | 97 | 0 | 0 |
| clear of all steel | 769 | 702 | 587 | 721 |

The other 691 have the block in the stock or its carrier (682), or within 0.05 mm
of a contact (9). No clear job that `main` posts is held. 20 jobs that `main` holds
go out, none with a block in steel. Three did so on the old head: each soft jaw has
its own range along the vise. The other 17 are packing at or over the real top of a
jaw with a step, with soft jaws: `main` reads that jaw higher than it is.

**Not repaired here:** a block in the jaw of a spare vise, one with no stock in it,
has only the note that the vise holds nothing. The bed rule is asked there, and the
jaw rule is not.
