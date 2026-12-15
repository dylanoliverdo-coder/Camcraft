## #5637 - The Multi-Axis Deburr planner sweeps a holder by its own outline, and a holder refusal names the holder

**What was decided.**

1. The Multi-Axis Deburr kernel (`camcraft_motion::multiaxis`) takes the
   shank and holder as coaxial bands (`AxisDeburrParams::bands`, type
   `SteelBands`). When the bands are given, each clearance law of the
   ride reads them in place of the two cylinders of `Shank`: the tool
   floor, the air height, the continuous sweep (`deburr_clear::sweep_clear`)
   and the verifier-column filter (`avoid::bands_hit_at`). With no bands
   the ride reads the two cylinders exactly as before.
2. The app gives the kernel the bands that the verify laws already sweep:
   `Cutter::shank_bands()` and `Cutter::holder_bands()` of the cutter that
   `run_job_arms` builds (`multiaxis_deburr_op::steel_bands`). Below a
   holder foot that stands beside the shank, the shank band has the stated
   shank radius (#2199). From the foot up, each band is the holder outline.
3. When edges were kept and no pose is clear, the refusal says so and
   gives the counts. It comes before the refusal of the edge filter. #5635
   landed the same order on `main` first (`deburr_unreached::Unreached`);
   the merge of `main` keeps its wording and adds to it. A segment that a
   pose reaches with the cone alone, but not with the shank and holder, is
   counted apart (`Unreached::alone`, "by the shank or holder alone"), in
   the refusal and in the skip note, and the "no pose reaches" refusal
   then adds "check the holder and its projection".
4. A scoped cache stamp salt, `multiaxis-deburr-holder-outline-5637`
   (`stamp_deburr_holder.rs`). It applies to a Multi-Axis Deburr whose tool
   carries a spindle-frame body. `GENERATOR_OUTPUT_VERSION` stays at 4.

**Why.**

- The defect. `tool_body::judged` gives each single-cylinder law the tool
  that encloses the body (`HolderProfile::enclose`): the shank widened to
  the widest radius of the body beside it, over the whole shank length,
  and one holder cylinder of the widest radius above. The Deburr kernel
  read that as its `Shank`. For a holder at projection 25 on a tool 50
  long, the kernel swept a D31 "shank" from the flute top (10 above the
  tip), 15 mm below the real holder foot. Each tilted pose on a vertical
  corner put that cylinder into the part. Reproduced on `main`
  `6f758108d`: projection 25 and 45 refused, projection 50 cut.
- The fix must not make a check looser than the steel. The bands are the
  same bands that verify reads, so the planner and verify judge one
  shape. Each band is never smaller than the body over its span
  (`HolderProfile`'s law), and below the foot the band is the stated
  shank. A band that reaches the part still blocks the pose (pins below).
  If the bands do not fit the kernel's cap (65), the kernel keeps the two
  enclosing cylinders, which can only over-report.
- The refusal. With a pick, `EdgeFilter::empty()` answered "the picked
  edges hold no exposed edge" each time the ride kept nothing, also when
  the edges were kept and each pose was blocked. That text sends the user
  to the edge pick. The unreachable count is now read first.
- The stamp. The planner output changes only for a Multi-Axis Deburr whose
  tool has a spindle-frame body (more edge segments have a clear pose). A
  tool with no body gives byte-identical moves (pin
  `bands_equal_to_the_two_cylinders_give_the_same_ride`). An old cache of
  an affected operation is not unsafe: it was planned against a larger
  shape. It is incomplete, so it reads Stale once. The scoped salt follows
  #3452, #5609 and #5681. The open PR #5789 already carries a
  `GENERATOR_OUTPUT_VERSION` bump with the 22 example projects written
  again; a second bump here would conflict with it file by file, and would
  make each cache of each kind stale for a change that only this kind with
  a body can see. No committed example has a Multi-Axis Deburr.

**Dropped.**

- A change of `HolderProfile::enclose`. Two cylinders cannot describe a
  D25 nose under a D63.5 flange. To cut the shank at the holder foot and
  stand the widest cylinder there is also conservative, but it is worse
  for each other single-cylinder reader (the four other multi-axis kinds,
  `stock_top`, `live_traverse`), and it changes their output.
- A new field on `Shank`. `Shank` is `Copy` and has literals in 12 places;
  the four other multi-axis kinds read it. They keep the two cylinders.
  That they still plan against the enclosing cylinders is the same class
  of defect for those kinds (shank-avoid tilt); it is not in this issue.
- A `GENERATOR_OUTPUT_VERSION` bump 4 -> 5 (the #3704 rule read to the
  letter). It is the alternative that a reviewer can ask for. Cost: the 22
  example projects and three stamp pins captured again, and a conflict
  with #5789.

**What stays open in #5637.** Verify cases (B) and (C) of the issue are not
closed by this change and were not reproduced as holder defects:

- The verify laws already read the stepped shank and the body's bands
  (`Cutter::of(..).with_body(..)`, #835, #2199). No verify law read the
  wrong outline in the code that was traced.
- On a test solid like case (C) (a block with a flange on top, the top
  edge along Y 0), `verify` reports `shank/holder at move 3, 4, 8, 9, 13`
  with **no holder at all**, and the same list with CAT40 ER32 and CAT40
  Shrink 8 mm at projection 25 and 50. So these findings do not depend on
  the holder. They come from the reach law on the entry and exit moves of
  the ride, which the planner proves with its exact sweep.
- Before this change the planner picked other poses and skipped other
  segments at projection 25 than at 50 (5 skipped against 1), so verify
  saw another program. After it, projection 25, projection 50 and no
  holder give the same notes and the same findings on that solid.
- Case (B) needs the window block laid over. It was not run.

**Pins.**

- `camcraft-motion` lib, `multiaxis::deburr_axis_tests::bands::`
  `a_holder_outline_is_swept_at_its_own_heights_not_as_its_enclosing_cylinders`
  (the before reading: enclosing cylinders 0 of 4 vertical corners, own
  outline 4 of 4),
  `a_band_that_reaches_the_part_blocks_the_pose_and_the_note_names_the_holder`,
  `bands_equal_to_the_two_cylinders_give_the_same_ride`,
  `a_picked_edge_that_only_the_holder_blocks_is_refused_by_the_holder_not_by_the_pick`,
  `a_pick_on_no_exposed_edge_keeps_the_pick_refusal`,
  `bands_with_no_shank_and_too_many_bands_are_refused`.
- `camcraft-app` `mcp`, `multiaxis_deburr_holder::`
  `a_library_holder_at_a_short_projection_is_judged_by_its_own_outline`
  (CAT40 Shrink 8 mm at projection 25, 45 and 50: generated, nothing
  skipped, verify clean) and
  `a_holder_that_reaches_the_part_is_refused_by_the_holder_not_by_the_pick`.
- `camcraft-app` lib, `operation::stamp_deburr_holder::tests::`
  `a_multiaxis_deburr_with_a_holder_body_saved_before_5637_reads_stale` and
  `a_tool_with_no_body_and_each_other_kind_keep_their_stamps`.

**Cost to change later.** The kernel field is additive: a later change of
`Shank` to bands for all multi-axis kinds can replace it. The salt is one
line; a later `GENERATOR_OUTPUT_VERSION` bump does not need it removed.

## Re-port onto the joined ride (#5636), 2026-12-09

**Chosen.** `main` moved the posing loop into `deburr_ride::Ride` and
`clipped` into `deburr_station`. The merge of `main` ports this PR's law
there without a change of meaning: `Ride` and `clipped` take the judged
`Steel`, and a stretch that every pose blocks, while a pose clears with
the cone only, is `Skip::Blocked { alone: true }` and feeds
`Unreached::alone`. The cone-only probe has no joints and no neighbour
excuse, as the probe of the old loop had none.

**Why.** It keeps one place for the pose search (main's) and the same
two pins red under a mutation that drops the count.

**Dropped.** A separate `Skip::Alone` variant: it would need a second
arm at each `Skip` match for no gain.

## Line budget, 2026-12-09

**Chosen.** `generate.rs`, `stamp.rs` and `tests/mcp.rs` stay at the length
they have on `main`. `path_with_holder` sets the holder bands and calls the
kernel, so `generate.rs` changes one call and adds no line. The holder salt
call replaces two lines of the `#5636` comment, so `stamp.rs` is one line
shorter than `main`. The MCP suite is a module of `multiaxis_deburr_range.rs`
(88 lines on `main`), so the 972-line `mcp.rs` list does not grow.

**Dropped.** Two new lines in `generate.rs`, two in `stamp.rs`, and a new
`mod` in `mcp.rs`.

## Re-port onto the fixture obstacles (#5810), 2026-12-11

`main` gained the obstacle check of #5810 (PR #6031): the posed tool is kept
off the workholding and the table by `DeburrBand` bands (shank, holder and
spindle, `multiaxis_deburr_op::tool_bands`), and a blocked stretch records
the obstacles that it strikes (`Skip::Blocked`, `holder_note`, the
`obs_list` of `Unreached`). It changed the same ride code as this PR.

**Chosen.** Two checks side by side, each one unchanged:

- The part check sweeps `Steel`: the holder's own outline, from the
  verify cutter (`steel_bands(cutter)`), or the two cylinders of `Shank`
  when there are no bands or too many. This is the check of this PR.
- The obstacle check sweeps what `main` sweeps: `Shank` and the
  `DeburrBand` list of `tool_bands` (or the two cylinders of `Shank` when
  the list is empty). This is the check of #5810, not changed.
- `Ride` carries both (`shank` and `steel`). A pose is cut only when both
  checks pass. `Skip::Blocked { hit, alone }` keeps the struck obstacles
  and the #5637 count. The "alone" probe sweeps the cone alone against
  the part, and the whole tool against the obstacles, so a stretch that a
  fixture blocks is never counted as blocked "by the shank or holder
  alone".
- The app's `ride` takes the cutter and sets `AxisDeburrParams::bands`
  before it calls `multiaxis_deburr_with_obstacles`, so `path_with_holder`
  is gone and `generate.rs` keeps the length it has on `main` (`stamp.rs`
  is now the same length as `main`, not one line shorter). The refusal
  texts carry both additions: `, or obstacle (<names>)` and `, N of them
  by the shank or holder alone`.

**Why.** The two band lists come from two fit rules that were reviewed
apart. The verify cutter (`Cutter::with_body`) falls back to the
enclosing cylinder when a body or a neck does not fit the tool, so it can
only over-report. `tool_bands` reads the raw `HolderStack` bands of the
steel geometry (`undercut::fixture_geom`) and adds the spindle. If the part
check took the raw list, it could lose the fallback of the cutter. If the
obstacle check took the cutter's list, it would lose the spindle and the
steel geometry. Either change would weaken one check. Two lists keep both
checks as strict as they were.

**Dropped.** One band source for both checks (derive `SteelBands` from
`tool_bands`, or `DeburrBand` from the cutter): see "Why". A later issue can
join them when one fit rule covers both, with its own review.
