## #3325 - The 2D Pocket takes a start point and an exit point

**Decided.** The 2D Pocket joins the 2D Offset, the Circular and the 3D
Pocket as a kind that takes start and exit picks (`PickCapability::Region`).
The picks seat the first and the last ring of each level: the first pass of
every level starts at its point nearest the start pick, and the last pass
ends at its point nearest the exit pick. Under a zigzag plan (the seeded
Auto strategy resolves to Zigzag on a non-circular boundary, or Zigzag is
stated) the first pass is an open row: the seat flips it to its nearer end,
the 3D Pocket's law. The plan closes with the rings of the area's boundary,
so its last pass is a ring, and the exit seats on it as on a ring plan. The X and Y of a pick are read; the
Z is not (each level descends at the pick), and the path says so in one note
(`POCKET_PICK_Z_UNREAD`).

- The seam carries the kind's name: `LevelSeam` gains a `pub kind:
  &'static str` field and a `with_kind` builder. The refusal texts of
  `offset_picks::seat` and `offset_picks::held` read `seam.kind` instead of
  the hard-coded "2D Offset", so one seat serves both kinds and each
  refusal names its own kind. The 2D Offset entry sets `"2D Offset"`, the
  2D Pocket entry sets `"2D Pocket"`. The 3D Pocket and the Circular seams
  keep `""`: the 3D Pocket names itself in its own texts in `machining3d`,
  and the Circular turns its picks into its own `CircularPicks` struct.
- The Pocket path gets its own entry, `pocket_picked_on` in
  `pocket_seat.rs`, beside the Offset's `offset_picked_on`: the plain rings,
  the rings round "Do not touch" parts, the carried-stock holes, and the
  held check. An empty seam is the automatic path, byte for byte.
- The seat reads the plan's shape: `offset_picks::seat` gains a `zigzag`
  flag that each caller sets from its resolved strategy - `pocket_emit.rs`
  passes the strategy it emits under, `pocket_avoid.rs` the level's actual
  strategy - and `seat_level` runs with it, the same law the 3D Pocket's
  `seat_plan` uses (`matches!(Zigzag | Auto)`). Under a zigzag plan the
  "closes no ring" refusals do not fire: an open first pass flips
  to its nearer end, and the reach law still refuses a pick farther than
  1.5 diameters from it. The ring plan's refusal texts stay word for word,
  so the merged 2D Offset pins stand; the zigzag reach refusal mirrors the
  3D Pocket's ("... or at an end of its first zigzag rows"). The exit
  reach text names "the last pass", not "the last ring", since the rework
  of 2026-12-31, and the 2D Offset's exit pin moved with it; the text is
  true for each plan.
  The recorded
  consequence of a flip: the flipped first row cuts in the opposite
  direction, so under a start pick that one row runs against the
  operation's climb setting; the merged 3D Pocket row-end law carries the
  same consequence. The other passes keep their direction and their order.
- A pick with Rest machining is refused by name, in the same words at both
  doors: one text, `pocket_pick_refusal`, read by the command door
  (`pick_refusal`) and by the generator. The rest pass cuts after the last
  level and ends where its last crumb ends; the pocket's rings end before
  it, so a point could not seat on either.
- A tilt with picks is refused at both doors: the command door
  (`tilted_what` names the 2D Pocket) and the generator
  (`pocket_tilt_refusal`). The generator is the door's second check, for a
  project file or a caller that skipped it - the role `holes_in_pick_order`
  plays for the hole order. The first head of this PR carried no generator
  guard: the pre-read of 2026-12-31 (comment 8247804041) named the
  project-file path the door does not cover, and this head closes it.
- The MCP text names the Pocket's rules beside the Offset's, and the region
  list of `edit_operation` names the kind (it is built from the capability
  registry, so it follows the code).
- The property page draws the Start and Exit groups for the 2D Pocket in
  the same rows as the 2D Offset (`offset_pick_rows.rs`), with the Pocket's
  limits in the row help.
- The two tests that list the kinds that do not take a pick yet
  (`start_exit_shared.rs`, `start_exit_tests.rs`) name other owed kinds now
  (round 3 below). Two pins move with the change, because the registry
  really changed: the region arm of
  `every_kind_has_one_pick_capability...` names the 2D Pocket, and the
  schema pin of `start_exit_shared/pocket3d.rs` names the new region list
  ("2D Pocket, 2D Offset, Circular, 3D Pocket").

**Why.** The seat and the held check of the 2D Offset already run on the
Pocket's emit path (`pocket_emit.rs` and `pocket_avoid.rs` call
`offset_picks::seat` for every pocket), so naming the kind on the seam gives
both kinds correct refusals in one change, and keeps one mechanism instead
of a second copy. The empty seam keeps every golden byte-identical: no path
changes until a pick is stated. The refusal at both doors in one text keeps
the command and the generator honest with the same words.

The zigzag flag: the seeded 2D Pocket carries strategy Auto, and Auto
resolves to Zigzag on a non-circular boundary (`pocket_strategy.rs`).
Under the ring-only law every start pick of a default pocket was refused
("the first pass ... closes no ring there"), so the issue's Pocket row -
the descent place of the first pass, at the pick - could not hold for the
default operation. The 3D Pocket already seats picks at the ends of its
first zigzag rows (the merged law in `seat_level`), and the 2D Offset
hard-codes Waterline (`generate.rs`), so the flag is false for every
Offset plan: no Offset behaviour changes and its pins are untouched.

**Considered and dropped.**

- A separate Pocket seat module: dropped. The Offset's seat and held check
  are already the Pocket's seat; a copy would split one mechanism in two.
- A test-only fix for the zigzag refusal (pin the exact seating on a
  Waterline fixture): dropped. It would ship the Pocket slice refusing
  every start pick under the default Auto strategy, against the issue's
  Pocket row.
- A kind on the 3D Pocket and the Circular seams: dropped as above; their
  texts live elsewhere and the Circular keeps its own struct.
- A kind-neutral refusal ("the operation closes no ring there"): dropped.
  The design of #1448 names the kind, and the Offset's texts already do.
- A generate-side tilt guard: dropped at first (the 2D Offset has none;
  its command door refuses the pair, and the Pocket mirrored it); the
  pre-read of 2026-12-31 named the project-file path the door does not
  cover, so the rework adopts it - `pocket_tilt_refusal` in the generator,
  the second check as `holes_in_pick_order` is.
- A UI pin for the taken Pocket rows: deferred at first (the taken rows of
  the other region kinds carried no UI pin either); the rework of
  2026-12-31 adds it. The pre-read named the gap the deferral left: the
  rows promised the viewport click, but `pick_tab` and `marks` did not name
  the 2D Pocket, so the click was thrown away and no marker drew. The
  rework names the kind in both, and two tests pin it:
  `the_pocket_states_and_clears_its_start_and_exit` (rows and pick tab) and
  `a_pocket_takes_the_viewport_pick_and_shows_its_marks` (the click path).

**Cost to change later.** The `kind` field is additive; a third kind that
seats rings sets its own name and nothing else moves. The refusal texts are
one line each. A slice that lands an owed kind takes its name out of the two
not-taken tests.

## Rework round 2 - the pre-read of 2026-12-31 (the ORDER for #10330)

Two points of a reviewer's pre-read were checked against the code; the
verdicts and the repairs follow.

- **Point 1 - Pre-drilled entry with a pick: true.** `predrilled::reseat`
  reorders and splits the passes onto the proved hole before
  `offset_picks::seat` runs, and `predrilled::entry` plunges at the hole
  ahead of every entry arm, so a stated point cannot hold on the reseated
  plan. The issue text leaves pre-drilled entry positions to their own
  issue, so the pair is refused by name at both doors (the rest and tilt
  pattern): `pocket_predrilled_refusal` now in `pick_refusals`, stated at
  the command door arm and at the generator's second check. Pinned by
  `pocket_refuses_a_pick_with_predrilled_by_name`. The #1449 machinery
  itself is untouched.
- **Point 2 - the arc_meet bypass: true.** Round 2 judged it "not reachable
  as described" and said that `substituted_dive` and `dive_link` do not
  exist. Both statements were wrong. `substituted_dive`, `dive_link`,
  `dive_point` and `dive_room` are live code in `descent_dive.rs`. An Arc
  entry whose lead has no room becomes `Descent::Sub`: an axial dive into
  the stock (`substituted_dive`), then a flat link to the pass start
  (`dive_link`). On a fitted ring the ring's first arc follows. Those are
  the moves of an air entry too, so the guard of round 2
  (`p.entry == Entry3D::Arc`) still accepted a dive 11.115 mm from a pick
  whose limit is 9.000 mm. Round 3 replaces it.
- **The 400-line split.** `pick_kinds.rs` stood over 400 lines on main and
  grew with the round-1 rework. The by-name refusal texts and the hole
  order move to `pick_refusals.rs`; `pick_kinds.rs` returns under 400. The
  split is mechanical: the same texts, the callers rewired, no behaviour
  change.
- **Out of that push**, repaired in round 3: the zigzag refusal's advice
  wording, the MCP tools wording, and `take()` writing a pick beside Rest
  machining.

## Rework round 3 - the safety-floor review of 2026-12-31

**Decided.**

- **An air entry is on a record, never inferred.** The one entry that may
  begin farther than the reach from the start pick is the air entry of a
  start-side pass (`Descent::Air`): it goes down off the stock box, and its
  arc meets the ring at the pick. `air_entry::push`, the one place that
  posts it, now writes `AirMeet` (level, plunge, join) into the level's
  `AirRoom`. `offset_picks::held` excuses a level only when the plunge that
  reaches it is on that record and the recorded join is within the reach.
  `arc_meet`, which read the entry out of the moves, is gone. A vertical arc,
  a flat arc inside the area and each stand-in are measured where they
  begin. The 2D Offset uses the same check.
- **The check runs in the two emitters** (`pocket_emit`, `pocket_avoid`),
  where the record is, not in the two entry points after them. The order of
  the refusals is unchanged.
- **The class.** Each other reader of the pick path was checked: `entry_of`
  reads positions (where the descent that reaches a plane begins and lands),
  not a kind of entry; the 3D Pocket gets its dive from the descent code
  (`LevelSeam::descent`); the 2D Adaptive refuses in its planner. No other
  place on this path infers an entry from moves.
- **No pick beside Rest machining or Pre-drilled entry in the viewport.** A
  click writes nothing and says which setting to clear; no mark draws.
- **The not-taken tests have members again** (Swarf and Rotary Parallel at
  the command door, Rotary Parallel on the page). Round 1
  had left both lists empty, so the tests asserted nothing.
- **A seam without a kind** reads "operation" in a refusal.
- **Measured.** 1,200 random 2D Pockets (part walls, two islands, blind
  pockets, a "Do not touch" tower, open edges; each entry, plan and pass
  start): with no pick, each result is byte for byte that of main; of 3,600
  picked variants no held pick sat farther than the reach. One job that is
  held with no pick posts with an exit pick: the fitted arcs of its wall
  ring cut 0.0099 mm into the wall (main does that too, and holds it), and
  the longer picked ring keeps chords there, which clear the wall.
- **Files over 400 lines.** The inline tests of `pocket_emit.rs` and
  `start_exit_pick.rs` move to sibling files, and `pocket_avoid_seated_on`
  moves beside `pocket_seated_on`. No text of them changes.

**Considered and dropped.**

- To test the plunge against the stock box in `held`: dropped. It is true
  today, but it is a second reading of the moves, and it needs the resolved
  start side of each level again.
- A new field on `Toolpath` for the record: dropped. The record is needed
  only until the check, and the path type is shared by every kind.
