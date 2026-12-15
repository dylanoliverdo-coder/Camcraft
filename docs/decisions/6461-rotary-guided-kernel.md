## #6461 - Rotary Guided (1/5): the motion kernel

**What was decided**

1. **Stacked on #6299.** The kernel reads the #6288 cut-sense law
   (`rotary_flow_sense.rs`), which exists only on PR #6299. This branch
   starts from that PR's head (`d71414eeb`) with `origin/main` merged
   in (**Overlapping issues stack**), and it merges after #6299. PR
   #6356 (#6323) and PR #6335 (#6324) also change
   `rotary_flow_emit.rs`, but this slice needs neither: their lines and
   this branch's emitter lines do not touch, and each trial-merges
   cleanly with this branch. So this PR does not wait for them.
2. **The kind name is passed in, and Rotary Flow keeps its words.** The
   shared checks get `*_as(kind, ...)` forms, and the plain forms keep
   the Rotary Flow words, so their calls in `rotary_flow.rs` do not
   change. The emitter gets `named(kind)`, the chord walk a `kind`
   field, and `prove_path` a `kind` argument (one changed line in
   `rotary_flow.rs`). Every Rotary Flow string stays byte
   for byte, and the Rotary Flow suite and its Lift digest pass
   unchanged.
3. **The largest ball-centre radius is read before the passes.** The
   lead limit and the agreement limit are stated at `rho_max`. The
   kernel reads it as the largest mesh radius of the facets over the
   area plus the ball radius. A ball at that radius clears every facet,
   and the push-out reaches it over the outermost vertex. So the value is
   the largest pushed-out centre radius within the chord margin, and a
   steep or disagreeing guide is refused before any pass is planned. The
   notes state the measured largest centre radius too.
4. **The default limits.** The steepness limit is the lead of an
   80-degree helix at `rho_max` (`2 pi rho_max / tan 80`). The agreement
   limit is 2 degrees of helix angle at `rho_max`, read over windows of
   one ball diameter. The pass cap is 4096. Each one can be stated
   (`min_lead`, `agree_deg`, `max_passes`).
5. **The stepover is measured on the pushed-out ball centres.** At each
   grid station (every half ball radius along the axis), the distance
   between neighbouring passes is measured normal to each of the two
   passes, and the larger value counts. Two translates in theta are not
   parallel on a twisted flank, so one tangent can under-read the gap.
   The next offset is the largest one before which EVERY offset holds
   the stepover to the pass before it, at every station. The search
   scans out from the pass in spans. A span is taken only when no
   centre moves more than a quarter of the stepover across it, and
   every centre at its midpoint stands within the chord margin of the
   chord between its ends; a span that fails is halved, down to the
   chord margin's arc at the outermost radius (where a jump in the
   ground is sampled as it is). Distance to a pass is convex along a
   chord, so no offset inside a taken span stands farther from the pass
   than its farther end plus about that margin. The scan stops at the
   first sample whose gap exceeds the stepover, and a safeguarded
   secant refines inside that bracket only. So a groove or a rise
   between two passes is visited, not stepped over (the chord on the
   far side of the turn never reads as "near" either). The family
   closes when the scan reaches the end of the turn.
5a. **Where the ground folds concavely across the passes, the gap is
   read on the part (the ridge read).** The #6462 and #6464 workers
   found that verify blocks the steep screw bar (0.24 rad/mm, a lead
   of about 26 mm) with a rest of 0.72 mm at stepover 2 and 0.56 mm at
   the cusp default. Root cause, for the spacing's share: the gap of
   item 5 is the distance between the two passes' ball CENTRES, and
   the default stepover comes from the scallop law
   `step = sqrt(8 r h)`, which is flat ground's. That holds the cusp
   only where the ground between two passes is flat or convex under
   the ball. A twisted flat is a saddle: across the passes (normal to
   the helix the passes follow) it is concave, about 2.4 mm across at
   mid-flat on the screw (`k^2 a` and the twist term `k` of the ruled
   twist, `a` the flat's distance from the axis). There the valley
   between two balls stands below their chord, and two centres one
   stepover apart leave several times the cusp: the centre gap reads
   within the stepover while the part reads 0.25 mm of rest (4 mm
   ball, tolerance 0.05, default stepover 0.894 mm). The fix
   (`rotary_guided_ridge.rs`): at each grid station, from each pass's
   centre `c` to the other pass's nearest point `o` (a quadratic
   through its centres at three grid stations - on a steep twist the
   nearest point stands well off `c`'s station), the part point `s`
   nearest their midpoint is the valley. The nearer ball leaves
   `min(|s - c|, |s - o|) - r` there, said as the flat-ground gap that
   leaves the same, `g = 2 sqrt(min(|s - c|, |s - o|)^2 - (r + margin)^2)`.
   The station's gap is the larger of the centre gap and `g`, and `g`
   counts only where it stands past `|o - c|` (by 1e-6 mm), so flat
   and convex ground keep the centre gap bit for bit. So the spacing
   of each neighbouring pair is set by its worst station, read on the
   part. The pin `screw::the_steep_screw_keeps_the_cusp_on_its_twisted_flanks`
   (the #6462 screw's twist and corner radius, rows every 0.25 mm and
   eight strips across each flat, 4 mm ball, cusp default) reads the
   rest on the part by plain point-to-polyline distance: 0.250 mm and
   33 passes on `195b0f1a7`, 0.082 mm and 37 passes after, against the
   cusp plus the tolerance (0.10). One earlier pin moves: the lobed
   rotor (`spacing::a_lobed_rotor_is_proved_and_holds_the_stepover_on_its_flanks`)
   takes 45 passes instead of 44, its valleys folding concavely across
   the passes; its assertions hold unchanged. Every other Rotary
   Guided program in the suite keeps its pass count (flat or convex
   ground, where the read does not count).
   Two shares of the reported rest are NOT spacing, and this fix does
   not remove them:
   - The 6 mm ball (BN-0600) is wider than the saddle's 2.4 mm fold.
     Its centres then crease along mid-flat, the valley there is not
     the part point nearest the midpoint, and the rest grows with the
     distance of the nearest pass from the crease. On the fine mesh it
     reads 0.48 mm before and 0.39 mm after (29 to 31 passes). That
     ground is named in the notes (item 5b).
   - The #6462 fixture's bar is one quad per flat and per 0.5 mm row.
     Each warped quad (0.56 mm of warp) folds 77 degrees concave along
     its diagonal, and the walk's grid (every half ball radius) meets
     those folds at one phase: the chord walk's midpoint test sees no
     deviation and the passes ride over every fold. On that mesh the
     4 mm ball reads 0.35 mm before and 0.21 mm after, the 6 mm ball
     0.62 and 0.54. This is the test part, not the kernel, and the
     chord walk does not skip the folds. A cover read was tried: it
     checked each chord against the part every tenth of a ball radius
     and split the span where the ball would not reach. On this mesh it
     never split one, so the chords ride within reach of the part. The
     rest stands ACROSS the passes, in the folds' oblique valleys, and
     the fold note (5b) names it (a 0.94 mm fold for the 4 mm ball).
     Every chord's swept ball is checked against all facets and
     `prove_path` covers every move, so a coarse mesh cannot hide a
     gouge. The #6462 fixture needs 8 strips per flat and 0.25 mm
     rows.
5b. **A fold tighter than the ball is named in the notes, not refused.**
   Where the ground folds concavely across the passes tighter than the
   ball, no spacing finishes it. The ball rests on both sides and the
   floor between stays. After the family is planned,
   `rotary_guided_fold.rs` reads every neighbouring pair at every grid
   station on the part. It samples the part between the two balls'
   contacts (the part point nearest each of 7 points of the contacts'
   chord) and measures the rest that the nearer ball leaves there.
   Where that rest exceeds the flat-ground promise of the stepover
   plus the tolerance, the deepest sample lies beyond the chord from
   the balls (concave), and the circle through the two contacts and
   that sample is narrower than the ball, one note names it: the
   stations and azimuths, the tightest fold radius, the largest rest,
   and "use a ball of radius at most <fold radius> mm there, or leave
   the floor to rest machining". On the screw with the 6 mm ball it
   names a 2.52 mm fold (the analytic 2.4 mm) and 0.48 mm of rest.
   The program still plans, because the rule is "never gouge": the
   program is proved, and rest belongs to the finish verdict (the
   post's verify refuses a rest above the tolerance) and to rest
   machining. Rotary Guided already names ground that it leaves in a
   note (the lone stations it leaves uncut). A refusal would leave the
   user with nothing to finish the rest of the part. The note makes
   the refusal at the post explicable. The pin is
   `screw::a_ball_wider_than_the_screws_fold_is_named_in_the_notes`.
   It is red with the note removed, and red with the fold radius test
   at half the ball radius. The 4 mm screw pin asserts no such note,
   and no other program in the suite gets one.
6. **Uniform where it holds.** After the greedy family gives `N`, the
   uniform division `2 pi / N` (then `2 pi / (N + 1)`) is kept when it
   holds the stepover at every station, between each pass and every
   offset up to the next (the same scan). On a body of revolution it
   always holds (exactly so on a true revolution, and with `N + 1` on a
   faceted one). Otherwise the greedy, uneven offsets stay. The notes say
   which. On a cylinder the spacing where the passes run along the axis
   (a helix's 0-degree station) is therefore the uniform chord
   `2 R sin(pi / N)` at the ball-centre radius `R`, with `N` the least
   count that holds the stepover: the stepover rounded down to a whole
   division of the turn, not the stepover itself. The hand-change test
   pins that value within the chord tolerance, and that `N - 1` passes
   would stand wider than the stepover.
7. **A radius jump is refused, not split.** The issue allows a refusal
   or a Lift split. A jump means that the guide does not follow the
   flutes. A split program cuts the lands and the roots and leaves every
   wall, which looks like a finish and is not one. The law is that no two
   stations within half a ball radius of axial travel differ in radius by
   more than the ball radius. It is read on the grid row when the family
   takes it, and again on the walked centres. Air (a radial that meets no
   facet) still splits a pass with a Lift link, as the issue says.
   The walked read is the only one that sees a jump between two grid
   stations: on a two-lobed cam under a 2 mm lead the grid stations
   stand half a turn apart, at one height, while the pass climbs a lobe
   between them. The pin
   `guards::a_radius_jump_between_grid_stations_is_refused_by_the_walk`
   is red with the walked read removed (the program plans, 159309
   moves; its ball is proved, but it climbs 3 mm in a quarter turn) and asserts
   that the refusal stands off the grid. A NaN height fails both reads
   closed (refused), as `prove_path` treats a NaN clearance; so does a
   NaN gap in the family's scan (read as a crossing).
8. **The equator contact reads a touch band.** After the push-out, every
   centre stands one chord margin past the ball radius. So the guard
   reads each face within the ball radius plus TWO margins, and refuses
   when any of those faces stands at or above the equator about the
   station radial (cosine from the tip below 1e-3). A single nearest
   point does not work: the push-out always leaves the floor nearest by
   float dust. Each radial wall that the family steps toward lands in
   that band, so a radial flank is refused by name there. A wall across
   the passes that the band does not catch is refused as "a wall the
   radial ball cannot finish" when the next offset cannot advance past
   the chord margin.
   The guard reads its faces from the field's axial station bins, so
   the bins keep the same touch band past their ends. Both come from
   one function (`touch_reach` in `rotary_guided_pass.rs`). The bins first kept only the push-out's
   one margin. A face between one and two margins past the window's end
   was then missed beside the last station's ball. The refusal test
   `a_contact_past_the_window_end_inside_the_touch_band_is_refused`
   pins that face. No other pinned output moved.
9. **The exit feeds out.** The last pass leaves along its radial at feed
   to the clearance cylinder (#6323's law). The last centre stands under
   stock that was never cut there.
10. **Held ends.** The passes always stop at the model's end planes (the
    area is the model's own axial extent). When stated stock goes on past
    an end by more than a tool diameter plus the tolerance (Rotary
    Parallel's #2343 reach), the notes name that end as held. The entry
    plunge at each end is at plunge feed.
11. **The final proof is the only read of the links, plunges and exit.**
    The chord walk proves the cut chords; nothing else reads the moves
    between passes. The reach check (`validate_reach_as`, shared with
    Rotary Flow) keeps the retract cylinder one chord budget past the
    work plus the ball, which covers the index chords' sagitta but not
    the drift of the interpolated pose across a chord
    (`r (1 - cos(theta / 2))`, about 0.0016 mm for a 2 mm ball at a
    12 mm hop). A retract cylinder just past that check therefore
    sweeps the ball inside its radius over a ridge, and only the final
    `prove_path` refuses it. The pin
    `guards::a_link_the_retract_cylinder_barely_clears_is_refused_by_the_final_proof`
    is red with that proof removed (the program plans, 1168 moves); with
    the retract 0.02 mm higher it plans and is checked by the suite's
    own swept-ball read. Rotary Flow ends with the same `prove_path`
    over its own links, so the shared reach check is left as it is
    (it errs toward a refusal, never toward a posted gouge).
12. **The station grid is capped.** The grid (every half ball radius)
    is refused by name above `CHORD_CAP` (16384) stations, the chord
    cap of one pass, so a tiny ball on a long part never allocates
    without bound (pin
    `refusals::a_station_grid_past_the_chord_cap_is_refused`).

**Why**

- Stacked on #6299 (1): the cut-sense law is the issue's own rule for
  the pass sense, and copying it would leave two laws to keep in step.
- The kind name passed in (2): one set of shared checks, emitter, walk
  and proof serves both kinds, and Rotary Flow's pinned words cannot
  drift.
- `rho_max` before the passes (3): the steepness and agreement limits
  must refuse before any pass is planned, and the bound read from the
  mesh never under-reads the pushed-out radius.
- The default limits (4): an 80-degree helix is where a radial ball
  pass stops being a finish and Rotary Contour's job starts; 2 degrees
  of helix angle is below what a picked edge's facet noise shows.
- The ridge read (5a): the cusp is what the tolerance promises, and it
  stands on the part, not between the centres; the centre gap stays
  the measure wherever it already holds the cusp, so no earlier
  program changes.
- Spacing on the centres with a first-crossing scan (5): the issue's
  review finding is that a developed-cylinder step spreads on a flank.
  A search that may step past a crossing can skip a groove or a rise
  between passes and leave it uncut, while every measured pass pair
  still reads within the stepover.
- Uniform where it holds (6): a body of revolution must space evenly
  (the issue pins it), and the same scan keeps the uniform family
  honest between its passes.
- The jump refused (7), the touch band (8): the radial pose proves only
  the ball centre; a pass that feeds down a wall, or a flank cut by the
  ball's side, is not proved and must not be posted (Prime Directive).
- The feed exit (9) and held ends (10): #6323's law and #2343's reach,
  so the kinds behave alike at their ends.
- The two pins of 7 and 11: a safety check that no test turns red
  when it is removed is not pinned; each pin is a part only that check
  refuses.

**Considered and dropped**

- Stacking on all three open PRs (one parent only), or waiting for them:
  the kernel needs only #6299.
- A wrapper that rewrote "Rotary Flow" into "Rotary Guided" in the
  returned errors: the kind name is passed in instead.
- A uniform `dtheta` from the developed cylinder at `rho_max`: on a
  steep flank it spreads the stepover by `1/cos(slope)` (the issue's own
  finding). The lobed-rotor test shows offsets tighter than that step.
- Splitting a jumping pass with Lift links (item 7).
- Growing the offset step by up to 2x while the gap stays under the
  stepover (the first search): it can step past a crossing and skip a
  groove between two passes. A test pins the groove case (red on that
  search, green on the scan).
- A scan at a fixed angle (a quarter stepover of arc at the outermost
  centre), or one that only bounds how far a centre moves between
  samples: a groove the ball wedges into has a sharp bottom in the
  centres, and two samples on its opposite walls can stand close
  together while the bottom between them is deeper than the stepover
  from the pass. Both stepped over the groove's bottom in the groove
  test. The midpoint's bend off the chord is what bounds the gap
  between samples.
- A looser bend than the chord margin: it would let the gap between
  samples exceed the stepover by that much. A tighter one costs rows
  on every pass. The suite's planning time rose by about a third.
- For the ridge read (5a):
  - The valley read along a line under the midpoint (the bisector in
    the pass's section, or the balls' mean contact direction). It
    finds a crease the balls straddle, but on a faceted flank each
    ball touches two facet folds and the line reads the fold between
    them at any gap, so the family could not advance and refused a
    "wall" on the screw (fine and coarse mesh alike).
  - The ridge read counted wherever it stood past the centre gap. On
    the faceted bodies of revolution it stood past it by float dust,
    the uniform division no longer held, and two uniform pins went
    red. At the rows' ends the nearest point of the other pass is cut
    off at the end station and stood too far: that read added passes
    for no part reason (51 instead of 37 on the screw).
  - For 5b, a refusal by name when the ball is wider than a fold. The
    program is safe, and the rest of the part is finished. The note
    and the post's verify together say what stays and why.
  - A cover read before the chord walk (each chord read against the
    part every tenth of a ball radius). It never split a span on the
    #6462 coarse mesh, so the walk does not skip folds (5a).
  - The other pass's centre at the SAME station as the valley's other
    end: on a steep twist it stands mostly along the pass, and the
    read was wrong in both directions.

**Line counts**

- New: `rotary_guided.rs` 373, `rotary_guided_twist.rs` 337,
  `rotary_guided_family.rs` 369, `rotary_guided_pass.rs` 227,
  `rotary_guided_fold.rs` 118 (the fold note of 5b),
  `rotary_guided_ridge.rs` 170 (the ridge read of 5a, with the centre
  gap's `gap`, `tangent` and `normal` moved out of the family, which
  stood at 395 before the read).
- `rotary_flow.rs` stays 513 lines (one line changed: the `prove_path`
  kind argument).
- `rotary_flow_pass.rs` (404 on main) and `rotary_flow_guard.rs` (471 on
  main) were over the 400-line law before this change and grew by the
  walk's `kind` field and the `prove_path` argument. They are split so
  both end under 400 lines, by a pure move with no behaviour change.
  The facet reach screen (`boxes_of`, `near`, `mesh_dist`) moved from
  `rotary_flow_pass.rs` to the new `rotary_flow_screen.rs`, and the
  pose and arc helpers (`center`, `axis_drift`, `arc_dev`, `pose_at`,
  `what`) moved from `rotary_flow_guard.rs` to the new
  `rotary_flow_guard_sweep.rs`. `rotary_flow_pass.rs` re-exports
  `boxes_of`, so every caller keeps its path. Line counts after the
  split: `rotary_flow_pass.rs` 364, `rotary_flow_screen.rs` 61,
  `rotary_flow_guard.rs` 393, `rotary_flow_guard_sweep.rs` 95.
- `rotary_flow_emit.rs` goes from 375 to 399 lines (the kind's name in
  its refusals, in rustfmt's shape).
- The tests are a sub-directory of the Rotary Flow suite,
  `crates/motion/tests/rotary_flow/rotary_guided/` (`mod
  rotary_guided;` in its `main.rs`), not a `#[path]` to a directory
  beside it (testing.md **New tests join a directory suite**).

**Cost to change later**

The limits are parameters with defaults, so a different default is a
change of one constant. The jump law and the touch band are one function
each in `rotary_guided_pass.rs`, and the band's reach is
`touch_reach` there. The kind's #6462 slice adds the operation and its MCP and CLI on top of `rotary_guided`, and does not touch these
laws.
