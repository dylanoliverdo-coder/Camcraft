## #4659 - Whole-model 2D Contour: owed notes of the #2460 and #2659 reviews

Bundle of #2539, #2673 and #2674. One entry for each choice.

### In-between band, and a note when it has no floor level (#2539, owed from #2436)

- **What was decided:** when the outline changes between the last cut level
  and the next flat level (a step shorter than the stepdown), the contour
  cuts an in-between band at the floor of that step, and does not refuse.
  When that band has no floor level, the contour gives a note ("the outline
  changes between Z a and Z b but has no floor level there - that wall is
  not cut; reduce the stepdown") and goes on to the next flat level. It does
  not stop with an error.
- **Why:** a refusal would block every part with a step shorter than the
  stepdown, and the user's only cure would be a smaller stepdown for the
  whole operation. The in-between band cuts the wall where it can. Where it
  cannot, the material stays on the part (no gouge), and the note names the
  Z range, so the result is never silent.
- **Dropped:** refusing the operation (blocks legal parts); cutting the
  in-between outline at the next flat level (that level is under the step,
  so the ring would gouge the wider part).
- **Cost to change:** small. `plan_whole` and its protected twin hold the
  choice in one arm each; the pins are in `contour2d/contour_whole_owed.rs`.

### The cover holds only the rings that keep a level (#2674)

- **What was decided:** after `trim_ladder`, a band adds to `cover` only the
  sweeps of the rings that keep a level (`contour_whole_reach::grow_cover`).
  When every ring keeps a level, the band's whole `center` is used, as
  before, so the output of every existing case is unchanged.
- **Why:** the cover says which material a pass removed. The second review
  of PR #2659 proved that a trimmed ring in the cover cannot make a later
  pass start too deep, but that proof lived only in a review comment. Now
  the code itself keeps the invariant. No reading of a generated path on
  `main` shows the old rule. A probe over the `contour2d` suite finds 4
  bands that trim a ring away: 3 in band 0 with an empty cover, and 1 in
  the in-between band of
  `contour_whole_no_floor::in_between_band_names_the_uncut_range_of_the_ring_without_a_floor_level`,
  whose path and notes are identical under both rules. No app catalog,
  golden or operations case hits it. So the pin is a unit test of
  `grow_cover`; the old rule turns it red. The planners grow the cover only
  through `plan_band`, from the ladder of the band they emit, so a call
  site cannot pass the untrimmed ladder without emitting it too.
- **Dropped:** a per-ring union of sweeps for every band (the same area, but
  other polygon vertices, which could move the freshness test of later
  bands by offset noise).
- **Cost to change:** small; one function.

### The thin strip under `FRESH_HALF_WIDTH` stands (#2673)

- **What was decided:** a ring whose sweep reaches less than 0.05 mm outside
  the sweeps cut before it is still not stepped down from Top Z. The strip
  is named in the user guide (`docs/user-guide/contour-whole-model.md`).
  The test `contour2d/contour_whole_strip.rs` measures it on a round
  chamfer that grows 0.02 mm per mm, stepdown 2: strips 0.040 mm wide, the
  tallest 20 mm (Top Z to Bottom Z, the last band).
- **Why:** the radial engagement is under 0.05 mm, the load of a light
  finish pass. Stepping each such ring down from Top Z would add a pass at
  every level above it for every band of a slow draft: many passes, nearly
  all in air. The threshold also keeps the offset noise of two slices of one
  wall from being read as new material.
- **Dropped:** a note on the path each time it happens (a real 0.04 mm strip
  and the slice noise cannot be told apart by the freshness test, so the
  note would also come on parts that do not grow); a smaller threshold (the
  noise then steps rings down that need no step).
- **Cost to change:** small. One constant and the pin's bounds.

### Smaller owed items (#2539)

- **Pick miss by type:** `contour_start::pick_ring` and `pick_exit` return a
  miss (no ring within reach) as `Ok(Some(Err(..)))`, apart from the hard
  refusals. The whole-model planners defer a miss to a later band by type.
  Before, they matched the message text ("farther than", "no contour ring"),
  which a text edit could break silently. Dropped: a new `GenError`
  variant (wider than this need).
- **`first_split` counts holes after the tool offset:** kept. The band's own
  hole rings are offset rings, so the next section is compared after the
  same offset. A hole narrower than the tool closes under the offset; an
  Outside contour cannot enter it, so it must not split the band.
- **"levels below skipped" on a bore that narrows:** the note of a hole ring
  is not handed on when a hole of the next band's region lies inside it:
  the next band cuts those levels in the narrower bore. A blind bore keeps
  its note. Dropped: dropping every hole note of a band that continues (a
  blind bore's note is true and useful).
- **Messages:** the notes and stop messages of both planners are built in
  one module, `contour_whole_say`, so the two cannot drift. The two texts
  that held about 30 spaces of source indent now read as one line.
- **Band limit:** the "too many outline changes" stop is a guard. Each band
  lowers the ceiling to a vertex plane or advances a flat level, so a
  finite model ends the loop first; no fixture reaches the limit. Its text
  is pinned by a unit test.
- **Real tip:** `operations/contour_whole_real_tip.rs` is the whole-model
  twin of `real_tip_contour.rs`: the same filleted part with no faces
  picked, generated through the app, verifies clean with the bull nose's
  real tip and with the flat end mill, down past the fillet's foot.
