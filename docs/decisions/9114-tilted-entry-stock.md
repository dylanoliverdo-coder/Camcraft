# docs/decisions - #9114: the entry rapids of a tilted 2D Contour read the stock's own top

## #9114 - Tilted 2D Contour: entry rapids into stock over Top Z, and the post is refused

**What was decided.** Nine choices, taken unattended while the issue was
worked (repro-first: the baseline readings are in the PR body).

1. The dive paths stop their rapid over the stock's own top at the
   contour's own sites, not in the shared dive: the graze at the
   lead-in's start (`graze`, `crates/motion/src/machining2d/
   contour_step.rs`) reads `contour_arc_lane::rapid_top` for the stop
   it hands to `feed_down_over`. This is the job's first entry rapid -
   the reported symptom - because the wall-side branch of the level
   walk pushes the Rapid and then grazes at the lead-in's start. The
   shared `feed_down_over` (`descent_dive.rs`) keeps the base law and
   the scalar material top: a first edit lifted the gate there, and
   the measurement showed it moved four suites that are not contours
   (dropped, with the reading, below). An upright frame keeps the
   material top it is given: the application finds the carried stock
   by the dive of that rapid (#1559).
2. `plunge_contour_auto` (`crates/motion/src/machining2d/axial_entry.rs`)
   reads `contour_arc_lane::rapid_top` for its stop too: the ring-to-ring
   closed-ring stops take the same law the arc entry has used since.
3. A row whose stock stands exactly the plunge height over Top Z (the rows
   that post today) changes its stop: it ended at the stock top, it now ends
   at the stock ceiling plus the plunge height, over the stock. The bite stays
   zero; the change is the PR body's record for Done-means item 2.
4. The tilted note (#104's "Top below stock") is read along the tool axis:
   a new `top_stock::note_frame` compares the frame's Top with the frame's
   stock cap (`lk.approach.stock_top`, the same read the entry rapids take),
   and it is called in the tilted arm of `generate.rs`'s `match &frame`. The
   upright arm's note pipeline (facet read, `carried_note`) is not run for a
   tilted frame at all - that is the issue's second point: the tilted row
   carried no note. The upright arm is untouched.
5. The app pin drops the world-Z stepdown assertion the #9058 probe gives;
   the stepdown law of the first cut stays pinned at the motion level.
6. The `contour_band_start_stock.rs` workaround rows retire: their
   `all=false` (the first rapid of a tilted job is not read) existed for
   #9114 alone, and the fix removes it, so every rapid of every row is read
   from move 0.
7. The fresh band of `wall_ramp` (`crates/motion/src/machining2d/
   contour_wall_ramp.rs`) reads `contour_arc_lane::rapid_top` for its stop
   too, instead of `p.entry_top()`: a Ramp first band over stock is the
   same stop law at another site (measured on the #9114 baseline: the fresh
   band's rapid ended at Z 27 = Top + plunge inside the stock at Z 30).
   Upright keeps `entry_top()` byte for byte, because `rapid_top` returns
   `entry_top()` when `rapid_at_stock_cap` is false.
8. The app pin's rapid assertion is the issue's own law - a rapid does not
   END in stock (an endpoint read: `m.to.z < stock`, the bite is how far the
   end stands below the stock top) - and not a pass-through conviction. The
   verify law's own reads stay in the pin as its safety assertions: no
   `RapidInStock` warning, and the post is not refused. The probe's first
   draft convicted the ascending band-start retraction (the tilted ring's
   lift back to clearance, world move #111: Z 20.90 to Z 35.67): the
   repository's verify law (`crates/sim/src/verify/rapids.rs`) acquits it -
   its `surface_before` read is cut-aware, the kerf of the earlier ring cuts
   clears the footprint, and the measured fixed path runs with
   `warnings []` and a post that is not refused - while the probe's own
   heightmap under-clears that footprint and convicted a move the safety
   authority acquits.
9. The app pin's post assertion mounts the shipped A/B trunnion machine,
   states the pivot, and lifts the clearance over the posed-traverse sphere.
   The post reads the mounted machine: with none, it sees the default VMC,
   which states no tilting rotary, and the Fanuc dialect refuses every
   tilted move before it reaches the rapids - the pin must post on a machine
   that accepts the tilted moves at all. The only shipped machine with
   tool-tip control is the horizontal A/B (G550-style) machine, and it names
   the Fanuc post itself (#6542), so the same script that refuses the
   baseline's rapids posts the fixed path. A mounted machine that turns the
   work makes the setup state its WCS origin from the pivot (#5455, #6522,
   #3127): the test states `[0, 0, 0]`, the part centred on the origin. And
   the posed first-traverse law (#3084, #3100) then reads the work through
   every pose of the two work-turning rotaries: the far stock corner stands
   on the sphere of radius sqrt(2 * 45^2 + stock^2) about the pivot (70.36
   at stock Z30, 72.63 at Z35), and the first X/Y traverse - which the post
   runs at the clearance height while the rotaries stand at any pose - must
   ride over that sphere. The fixture's clearance was stock + 10, under the
   sphere, and the post was refused for the traverse: a machine-law reading,
   not the issue's rapids. The clearance is now stock + 45, over both rows.
   The stop law is unchanged by it: `stock_ceiling` reads
   `min(stock_top, clearance_z)`, and the stock tops (30, 35) stand under
   either clearance, so the rapid end - the pin's subject - is the same
   value at both clearances.

**Why.** (1) A tilted frame never carries: `LevelStock::carried` returns
`None` when the frame is not upright, so `material_top` stays empty and
`entry_top()` is the scalar Top Z - under a stock that is higher, the rapid
ends in uncut stock and verify refuses the post (`RapidInStock`). Threading a
carried top through the frame would re-open the upright carry law (#1559)
for a frame that must not carry; `stock_ceiling` is the law the codebase
already applies to the arc entry and the later-band leads
(`contour_band_start.rs`'s raised clone, #4131), so the dives now agree with
it. The wiring was already there: `stock_top_in_frame` sets the frame's cap
into `lk.approach.stock_top`, and `LevelStock::remaining`/`carried` are
upright-gated, so the cap survives to the generator in a tilted frame - the
dive simply never read it. (2) One stop law, read at the contour's sites
that stop a rapid over material in a tilted frame: the graze, the auto
plunge and the fresh band of a Ramp entry (decisions 1, 2 and 7). The
shared dive keeps the scalar top, because the measurement showed the
gate there moves the non-contour suites (dropped, with the reading,
below). (3) The stop law is one law: `stock_ceiling` raises the
entry top to `min(stock_top, clearance_z)`; a row at exactly Top + plunge had
been stopping at the stock top by arithmetic coincidence, not by law.
(4) The declared box stock has no facets (`stock_facets` is `None`), so the
upright note's facet read falls back to the part's own facets and never sees
the stock; and a world-Z top is not a tilted frame's top (#104's own comment
at the call site). The frame cap is the stock's own top for this operation,
read along the tool axis - the same value the fixed rapids stop over. It is
the maximum over the stock and part bounds projected through the frame, so
for a stock larger than the part it can read higher than the stock directly
over the part's footprint; the note is advisory and the issue names the
upright case's note. (5) The #9058 probe measures per-cell penetration
against the world stock top; in a tilted frame the bottom-level ring leaves
the box under its bottom face (measured: world Z -4.38 on the B 10
fixture), so a blanket "first cut <= stepdown" assertion on the world path
measures a fixture artifact, not the reported behaviour. Repro-first: a pin
must assert the reported behaviour. The motion level pins the stop law
exactly (`contour_band_arc_lane.rs`) and the stepdown law of the tilted
Plunge row (the existing test in the same file). (7) One stop law, read at
the contour's sites: the fresh band of a Ramp entry is that site for the
Ramp rows, and the issue's repro table names Ramp too.
The !fresh bands of `wall_ramp` (the later-band lift, `lifted_from`) were
measured and left unchanged: their stop can also read under a stock on
later bands, but the probe of the failing rows masks it (an earlier feed at
the same station already lowered the cell top), it is outside the rows the
issue names, and changing it would move rows that pass today. It is
recorded here as a measured observation, not a fix. (8) The issue's Done
means names an endpoint property - "the rapid ends at or over the stock".
The ascending retraction is legitimate and necessary: a lift from under
stock cannot avoid traversing the stock region, and traversing at cut
level instead would be a lateral rapid in stock, which the law convicts.
The probe's pass-through draft measured that traverse against a heightmap
that never saw the earlier cuts' kerf, so it convicted what the cut-aware
law acquits (measured: `stock Z30 warnings []`, the post not refused). The
pin keeps the law's own reads as its safety assertions, so nothing is
weakened: the endpoint pin catches the reported defect (on the baseline the
entry rapid ends 7.637 mm under stock Z 30, at world Z 22.36, move #745),
and the warning and
post assertions catch any rapid the law does convict. (9) The refusal chain
of the fixture proves each step: with no machine the script refuses the
tilted move ("tilted move on a machine without a tilting rotary"); without
the pivot statement the post is refused ("rotary pivot not stated"); with
the stock + 10 clearance the posed law refuses the traverse under the
sphere at 70.36. Each refusal was answered by the next statement, and the
final fixture posts the fixed path. The sphere is a true law, not an
artifact: a user who runs this tilted operation on a two-rotary trunnion
machine faces the same traverse requirement, so the fixture satisfies it.

**What was considered and dropped.** Lifting the stop gate in the
shared `feed_down_over` for every dive (dropped after measurement: the
quick gate came back red on four steps that are not contours - the
no-stock plunge run of #9441, the area controls, the drill prior of
#9001 and the catalog multiaxis index; with the shared edit reverted
all four were green and the catalog goldens restored byte for byte, so
the lift moved to the contour's own sites, where the pin and the
entry_links suite measure it); passing `material_top` into the tilted
frame (dropped: the frame must not carry, #1559 is upright-only); reading
the stock per region in the frame for the note (dropped: a regional frame
read is a larger change than the issue asks, and the cap is the read the
operation's own rapids use); keeping the world-Z feed assertion in the app
pin (dropped: it asserts the artifact); putting the note branch in the
upright arm's call site (dropped after measurement: `match &frame`'s `None`
arm cannot run with `rapid_at_stock_cap` true - frame `None` sets the flag
false - so the branch was dead code there; the tilted `Some(f)` arm holds
it); leaving the `contour_band_start_stock` workaround rows at `all=false`
(dropped: their comment names #9114 as the reason, and the fix removes it);
extending the stop law to the !fresh bands of `wall_ramp` (dropped for this
issue: measured, masked by the probe, outside the issue's rows, and it
would move rows that pass today - recorded above as an observation); fixing
the emitter so the band-start retraction does not traverse the stock region
(dropped: an ascending lift from under stock cannot avoid the traverse, and
traversing at cut level would be convicted as lateral travel in stock);
keeping the probe's pass-through rapid pin (dropped: it is stricter than
the issue's law and the verify law, and it convicted the ascending
retraction that the law acquits); mounting no machine and asserting the
post refusal does not name the issue's rapid (dropped: the post is still
refused, for a machine-configuration reason, and the pin's claim weakens
from "the post is not refused" to "the post is refused for another reason");
dodging the posed law with another machine or post combination (dropped:
the only shipped machine with tool-tip control is the A/B trunnion, and
the sphere is the machine's true law - dodging it would prove less);
shrinking the stock so the sphere falls under stock + 10 (dropped: the
stock must surround the part, and a smaller stock changes the issue's own
geometry).

**What it would cost to change later.** (1) Three reads at the contour
sites: the graze, `plunge_contour_auto` and the fresh band of
`wall_ramp` each read `contour_arc_lane::rapid_top`, which is
`entry_top()` in an upright frame; a revert removes the three reads and
the old stops come back with them. The shared `feed_down_over` is
untouched, so no other operation's dives move with the decision. (2) One call site in `plunge_contour_auto`. (3) The stop of
the row-1-type rows moves up by the plunge height; a revert restores the old
stop and the post refusal comes back with it. (4) `note_frame` is additive;
the call in the tilted arm is a four-line gate. (5) The dropped assertion is
test-only; restoring it needs a frame-aware probe, which the motion level
already is. (6) Restoring the workaround rows is three `false` values and
the comment line. (7) Two reads in the fresh band of `wall_ramp`; an
upright revert is the same `rapid_top` gate the other sites carry, and the
!fresh bands keep today's law whatever that decision is. (8) The rapid pin
is one endpoint read in the probe; restoring a pass-through pin needs a
cut-aware heightmap - the law's Rest - which the motion-level stop pins
already cover. (9) The fixture chain is three statements and one clearance
value in the test file; a revert to the machine-less pin restores the
refusal-text assertion and loses the proof that the post is not refused.

## #9114 review fix (the reviewer's review 6552538081, ORDER 226468)

**What was decided.** Six points of the review, in one push.

1. The BLOCKER (a tilted first cut far over the stepdown posts with no
   finding): the review's smaller option, taken - `note_frame` names the
   engagement depth of the first level, as the upright carried note does.
   The note now reads: the stock box top along the tool axis (what is
   measured), the rapids stop over it, and "the first level can engage up to
   X mm, above the stepdown of Y" - X is the cap over Top, Y the Contour's
   `stepdown` (other kinds state no stepdown and the clause drops). The
   larger option (a tool-axis stepdown check at the dive) was dropped: the
   tilted arm sets `level_stepdown: None` by law (#3679), so a check there
   would re-open the carry law the frame must not run, and the review itself
   called the note the smaller fix. The new app pin
   `the_tilted_first_level_names_its_engagement_over_the_stepdown` asserts
   the finding or the depth on B 10 with stock Z 30 and Z 35: the named
   engagement is over the stepdown, the stepdown is named, and the frame
   note never leaks into the upright run.
2. SHOULD-FIX 1 (the note text): the same rewrite carries it - "approach
   rapids may enter uncut stock" is gone (the rapids stop over the stock
   now), and "over its region" is gone with it (the value is the whole box
   cap along the tool axis, not a regional read). The wording follows the
   review's own example.
3. SHOULD-FIX 2 (the mutation leaves the motion tests green): the new row
   `the_ring_to_ring_dive_of_a_tilted_frame_ends_over_the_stock` in
   `contour_band_arc_lane.rs` goes through `plunge_contour_auto` (ring to
   ring, stock Z 30 and Z 35 over Top by more than the plunge height) and
   asserts every dive's rapid ends at or over the stock. With the fix
   reverted at `axial_entry.rs` (the stop reads `p.entry_top()`), the stop
   is Z 27 and the row is red; the mutation check runs before the push.
4. SHOULD-FIX 3 (no version bump, no scoped stamp): the scoped salt
   `stamp_9114.rs`, the #9115/#9133 pattern - a tilted mill operation (the
   3+2 index of `OpParams::tilt` in a Mill2D/Mill3D section) reads Stale
   once. The scope is the operation's own declaration plus the section the
   generator's note arm guards; the stock is not a parameter, so each such
   operation takes the salt. `GENERATOR_OUTPUT_VERSION` stays 8 (the #9115
   and #9133 precedent).
5. The NITs: the bite-probe comments of the app pin now say what they do
   and do not see (the world-Z probe reads the bottom level under the box's
   bottom face; the motion row counts only feeds under Top Z, so neither
   sees the carried engagement - the note pin closes that); the Z 27 row's
   comment says its stop moves up (Z 27 to Z 29, the one law), not that it
   keeps its stop; the PR body's "not under the safety floor" line is
   corrected (`crates/motion/src` is under it).
6. The checked site (`contour_wall_ramp.rs`) needs no action; the pin
   covers the fresh band.

**Why.** The review is the record of what the fix must answer; each point
maps to one edit above, and the BLOCKER's rule ("each tilted path whose
first level takes more than the stepdown says so with the depth, as the
upright path does") is the pin's assertion.

**What was considered and dropped.** The tool-axis stepdown check (dropped:
the larger option, and #3679's `level_stepdown: None` is the frame's law);
a `GENERATOR_OUTPUT_VERSION` bump (dropped: it moves every operation's
cache, the #9115/#9133 precedent is the scoped salt); salting only the
Contour (dropped: the note text moves for every tilted mill kind with
stock, so the salt covers the kind the note arm reaches); a pin that pins
the exact engagement number (dropped as brittle: the number reads the
frame's cap, a fixture reading - the pin asserts the law: over the
stepdown, and named).

## #9114 review fix, round 2 (the gate at 3fc2f18491, ORDER 226468)

**What was decided.** The quick gate on `3fc2f18491` came back red on 3 of
218 steps; the mutation check passed on the same head. The three red steps
and their answers:

1. `clippy -D warnings`: one `useless_format` in the new app pin
   (`format!("stock box top Z")` with no arguments) - the string literal
   goes in directly.
2. `app suites: first_4axis_part` (`the_committed_project_posts_the_committed_program`,
   "inputs moved since generation"): the salt moves the stamps of the
   project's three tilted-face operations. Renewed with the test's own
   documented command (`WRITE_GOLDEN=1 cargo test -p camcraft-app --test
   first_4axis_part the_first_4axis_part_posts_its_indexed_program`). The
   posted program `examples/first-4axis-part.nc` came back byte-identical:
   the salt moves the stamps, not the output. The A0 faces carry no tilt
   basis, so three of the five stamps move. The site guide page is not
   touched: its excerpts are runs of the `.nc`, and the `.nc` did not move.
3. `app suites: example_catalog` (`posts_two_single_axis_indexes_and_one_tilted_pocket`,
   "Front pocket saved cache: Stale"): the catalog's tilted Pocket takes
   the salt. Its saved stamp is renewed in
   `examples/catalog/multiaxis/indexed/indexed.camproj` - the #9360
   precedent (`783018b45e`) renewed three stamps the same way, "only the
   stamps change". The output does not change: the case's `regenerates`
   and `rebuilds` tests were green on `3fc2f18491` with the salt in place.

**Why.** The salt's purpose is to make a saved project read Stale when the
output moves; a stamp that moves with no output change is renewed, not
reverted - the two precedents above did exactly that. The regeneration
measured the output identity for both fixtures (the `.nc` byte-identical,
the catalog's rebuild green), so no program or page changes with this
round.

**Comparison with the reference repair.** A reviewer agent posted a takeover on
the PR (the PR record read idle > 1 h; the repair was on disk and in the
gate), stated the facts before standing down, and released (PR comment
01:09:13Z, ownership release on #9114). Their fork commit
(`6e3ce767127f`, no gate) compares on three points:

- The note's depth: they read `raw_top` over `contour_travel::reach` and
  fall back to the corner; this repair names the frame's cap
  (`lk.approach.stock_top`). Kept: the cap is the read the fixed rapids
  themselves use, the review's smaller option is the note naming the depth,
  and the cap's limit (it can read over the travel region) is disclosed in
  the PR body's "Not exercised". The reach-based read stays a possible
  refinement if the reviewer asks for it.
- The salt's scope: they salt `OpParams::Contour { tilt: Some(_), .. }`
  only; this repair salts every tilted mill operation. Kept, with the
  measurement: the catalog's tilted Pocket stamp moved under the wider
  scope - the review's Contour ask is a subset of it.
- Side Inside (`contour_bore.rs` takes `entry_top()`) and the later bands
  of `wall_ramp`: not covered by either version. Recorded as an observation
  for a follow-up, outside this review fix (the later bands are already
  recorded above as a measured observation).

**What was considered and dropped.** Adopting the reach-based note read
(dropped for this round: a larger change the review does not ask for, the
limit is disclosed, and the pin asserts the law, not the number); salting
only the Contour (dropped: the catalog's Pocket proves the wider scope is
real, and the note text moves for every tilted mill kind); widening this
round to Side Inside or the later bands (dropped: outside the review's six
points, recorded as observations); reverting the salt instead of renewing
the stamps (dropped: the salt is the review's own SHOULD-FIX 3, and the
output did not move).

## #9114 pre-read fix, round 3 (the plain pre-read, PR comment 8208583374)

**What was decided.** A reviewer agent posted a plain pre-read of the head
`c0e631b0db` (PR comment 8208583374; not a counted review). Five findings;
the four this PR owns are fixed in one push, the fifth is recorded.

1. The agent ids in this file (finding 1): the two real ids are replaced by
   the role and the record link, as **No agent ids in documents** requires.
2. The note's stepdown clause (finding 2a): `note_frame` said "above the
   stepdown of Y" for every Contour under stock, also when the engagement X
   is at or under Y - a relation the numbers do not have (the issue's first
   row: stock top Z 27, Top Z 25, stepdown 5). The clause now states the
   true relation: "above" only over the stepdown (beyond `Z_TOL`), else
   "at or below". The new pin
   `the_note_names_the_true_relation_when_the_engagement_is_under_the_stepdown`
   reads the pin's own row - a box stock under Top, Z 20 under Top Z 25 on
   the B 10 fixture (the round-4 pre-read corrects the round-3 wording:
   this is not the issue's first row, which stands over Top at Z 27) - and
   names the relation the numbers have.
3. The note's rapid claim (finding 2b): "the rapids stop over it" was false
   for every tilted kind whose emitter does not read the cap - the frame
   flag marks the frame as tilted (`generate.rs`), and `contour_bore.rs`
   (Side Inside), `pocket_emit.rs`, `slots.rs`, `adaptive_troch.rs` and the
   ring traverse still travel at the entry top (the pre-read's motion
   probes M1 and M3 measured rapids under the stock top on those arms). The
   claim is dropped: the note states what is measured (the stock box top
   along the tool axis) and what is true of every kind (the engagement and
   the rapid-law pointer). The switched sites keep their pinned behaviour
   in the motion rows, and the move-level rapid law (`RapidInStock`) still
   judges and refuses every entry that travels under the stock, so nothing
   silent remains.
4. The guide example's stamp (finding 3): `examples/guide-multiaxis.camproj`
   carries one tilted operation ("Indexed Face1", B 20) whose saved stamp
   the salt moves. Round 3 renewed the stamp by hand to the probe-computed
   value. The round-4 pre-read (PR comment 8215619050) shows that renewal
   was wrong: the file's saved cache is the one saved at e8882e18c3
   (2026-12-19, #7770), and #9114's own note ("Top below stock", measured
   over the frame's cap along the tool axis) belongs to this operation's
   output - the stale cache holds 49 gouge warnings and no note at all. A
   renewed stamp over that cache stamps the operation Ok (#3704's hazard):
   the example would open fresh and show the old output. Round 4 rewrites
   the project with the tool instead of the stamp by hand: the demo
   builder `build_multiaxis_world()` plus `project::save`, so the moves,
   the warnings, the note and the stamp are one fresh state, verified by a
   reload (`status_of` Ok, the note present). The refusal test regenerates
   the operation in memory, so its collisions and its refusal are
   unchanged.
5. The quick-gate record and the two nits (finding 5): the three steps the
   last head had not re-run (`catalog_edge_work`, `center_cut_multiaxis`,
   `xtask gate map pin`) run with this round; the salt test names the
   tilted-Pocket positive and the kind-without-the-index negative; the
   three files carry their EOF newline.

**Finding 4 (the ring traverse under the cap) is not adopted this round.**
`contour_ring_link.rs` is not in this PR's diff: the traverse of a
ring-to-ring dive reads `entry_top()` as it always has, so with a retract
plane under the stock top the traverse rapids stand under the cap (the
pre-read's probe M1: 18 and 20 rapids under Z 30 at retract Z 27; M4: the
non-fresh bands, disclosed above). The move-level rapid law convicts every
such rapid and blocks the post, so the output is refused, never silent.
The fix is a behaviour change of the traverse - one law for every entry
rapid - outside this PR's scope and its review's points; it is recorded
here as a follow-up observation with the pre-read's numbers, and the note
claims no rapid behaviour, so no user-visible text is false while it
stands.

**What was considered and dropped.** Making the rapid claim per emitter
(dropped: the note reads the frame, not the emitter's path; the move-level
law is the truth, and the motion rows pin the switched sites); fixing the
traverse in this round (dropped: a behaviour change of a kind this PR does
not touch, with its own review); leaving the guide example stale (dropped:
the salt moves the stamp anyway, and a shipped example should open fresh).
The round-4 pre-read corrects the reason as round 3 recorded it: the
renewal does move the output (#9114's note belongs to this operation), and
"open fresh" needs the whole project rewritten with the tool, not the stamp
by hand - what round 4 does (item 4 above).

## Round-3 push: SHOULD-FIX 1 (the Ramp/Helix refusal) recorded, not changed here

The counted review of head `c0e631b0db` (PR comment 8209567934)
rates the Ramp/Helix regression SHOULD-FIX 1: a tilted Ramp or Helix job that
`main` posts is refused on the head (260 `Crossing`), and the refusal names no
way round. The coordinator's answer of 2026-12-30 (PR comment 8212462995) sets
two acceptable resolutions for the push after the review: the job posts as on
`main`, or the refusal names the Plunge entry.

**Why neither option is in this push.** *Posts as on `main`* reverts the two
changed lines of `contour_wall_ramp.rs` (the fresh-band ramp reads `rapid_top`
instead of `entry_top`). That reverts a law this PR pins: the first review's
inline check (comment 5092063511) records that with the file as on `main` the
Ramp and Helix rows of `the_leads_of_a_later_band_step_down_from_the_carried_stock`
go red. A revert is a motion-crate behaviour change under the safety floor and
needs its own pin change and review; it is not a text fix. *The refusal names
the Plunge entry* needs the entry kind at the diagnostic site: the `Crossing`
warning is read from the moves alone (`crates/sim/src/verify/warning.rs`) and
the user-facing refusal is the issues card ("the path crosses itself at one
depth"); naming the kind there crosses crates. Neither change is in this push,
and this push carries no gated change of either.

**What stands safe meanwhile.** The refusal is the safe outcome: the crossing
path is refused at the post, never posted silently (Prime Directive). The rare
case the review measured (6 of 133 paired arc-lead jobs at plunge height 0,
not the default; 1 of 700 random tilted jobs) keeps its refusal. The way round
is known and recorded: the Plunge entry posts the same first level, and a
linear lead posts (the review's own table). The note of this push claims no
rapid behaviour, so no user-visible text is false while the refusal stands.

**Recommendation for the follow-up.** Of the two, the refusal that names the
way round is the smaller and the safer: it keeps the ramp's safety law and adds
the diagnosis. The clean route is for the app to append the way-round sentence
to the toolpath when a tilted frame generates a Ramp or Helix entry, so the
issues card carries it without a sim-crate change. That is a follow-up with its
own pin and gate; it is recorded here so the record does not lose it.

## Round-4 push: the pre-read's findings, fixed and recorded

The round-4 pre-read of head `8086e22083` (PR comment 8215619050) reads the
head against `main` (merge-tree clean, `diff --check` clean) and rates two
findings, one gate-record gap and one nit. This push carries the fixes; the
rest is recorded here.

1. **The agent id (fixed).** This file's round-3 section named a real agent
   id, against **No agent ids in documents**; it now names the record link
   (PR comment 8209567934) alone. The file carries no other agent id.
2. **The stale cache stamped fresh (fixed).** Item 4 above: the guide
   example is rewritten with the tool (`build_multiaxis_world()` +
   `project::save`), so the moves, the warnings, the #9114 note and the
   stamp are one fresh state. The pre-read's other fix option - reverting
   the renewed stamp and leaving the example as stale as on `main` - is
   dropped: the coordinator's order of 2026-12-30 names the tool route, and
   a shipped example should open fresh.
   The rewrite's own measurements, taken in one run before the write and
   after the reload (a temporary in-crate probe; the probe is not part of
   this push, the builder is the ui demo builder verbatim):
   - the old file read `Swarf1` **Stale** (stamp 3817980713533905830) and
     `Indexed Face1` **Ok** (stamp 1082597276620123815, the hand renewal of
     round 3) - the finding itself: a hand stamp over the 2026-12-19 cache
     (saved at `e8882e18c3`, #7770) made the stale op read Ok;
   - both operations regenerate with identical moves (Swarf1 1684, Indexed
     Face1 315; every kind, feed, arc, rotary, coordinate and axis within
     1e-6): the toolpath is the example's toolpath, untouched;
   - the new stamps are the computed ones: Swarf1 13410143575352607845
     (the old file's was the stale one), Indexed Face1
     1082597276620123815 (round 3's computed value was correct);
   - the warnings move only where the code since the save moves: Swarf1
     `ShankHit` 1197 -> 1221 (+24) - the same identical moves under the
     current verify laws; the old cache predates them and already read
     Stale, so this is the staleness correcting itself, not a path change;
     Indexed Face1 keeps its 51 warnings and gains the #9114 note;
   - the written file reloads with both operations `Ok` and the note
     present ("Top below stock: ...");
   - the guide page's Swarf1 explanation and the site test that pins the
     example's cached counts follow the example (shank-hit 1197 -> 1221),
     as the site test's own message asks when the demo changes.
3. **The first-row misnomer (fixed).** The round-3 pin's doc comment and
   item 2 above called the pin's own row (box stock Z 20 under Top Z 25,
   B 10) "the issue's own first row". The issue's first row is A ±90 with
   stock top Z 27 over Top Z 25, and it posts; the issue records a tilt
   about B as not measured. The texts now name the pin's own row as the
   pin's own, and the tilt helper's doc comment says the same.
4. **The note's "stock box top" label (recorded, not changed).** The
   pre-read's algebra: on the pin's row the figure the note reports as the
   stock box top (Z 28.093 = 20·sin 10° + 25·cos 10°) comes from the part's
   AABB corner, not from the declared stock box (45·sin 10° + 20·cos 10° =
   Z 27.510). Whether the label the note carries ("... is below the stock
   box top Z...", `crates/app/src/operation/top_stock.rs`) names the right
   body is a production note-text question: the text is output, several
   pins assert its words (`stock box top Z`), and a change is an output
   change with its own pin and review. It is recorded here as a follow-up,
   with the pre-read's numbers, and nothing in this push changes it.
5. **The round-3 deferrals stand.** SHOULD-FIX 1 (the Ramp/Helix refusal,
   above) and the ring traverse under the cap (finding 4 above) stay
   recorded follow-ups; neither is in this push, and the pre-read frames
   their acceptance or opening as the coordinator's and the counted
   reviewer's decision, not the author's.
6. **The gate record (this push).** The round-3 quick record named its
   steps in prose and omitted some of the plan's steps. This push's head
   carries the full per-step table of `cargo xtask gate quick --base
   origin/main` in its PR comment, as the pre-read's finding 4 asks of the
   next head.

## Round-4 review (comment 8216280839): the findings, fixed and recorded

The full review of head `8086e22083` (PR comment 8216280839) rates one
BLOCKER, three SHOULD-FIXes and two NITs; the pre-read's two findings
(agent id, stale cache) are already fixed by the Round-4 push section
above, and its first-row misnomer NIT is that section's item 3. This
push carries the rest.

1. **The BLOCKER (contour_wall_ramp.rs:268, the two-boss job): fixed by
   the way-round note, not by posting.** The review's job (plate 60 x 40
   x 10, boss 14 x 16 up to Z25, stock box 90 x 90 x 25, 10 mm flat end
   mill, 2D Contour Outside, A -30.9, Ramp entry, arc lead 4, plunge
   height 0, stepdown 2, Top 25, Bottom 10, retract 60) is refused on
   the head: the tilted entry's feeds cross at shared depth, the
   crossing law reads them as `Crossing`, and the post refuses - while
   `main` posts the job. The review gives two fix routes: post as main
   where nothing stands, or name the Plunge entry from the tilted arm of
   `generate.rs`. **Chosen: the note** (the sanctioned route, coordinator
   comment 8212462995). Why: making the job post would loosen the
   crossing law or the entry law on the tilted frame - the laws #9114
   built and the review's own M3b mutation guards; the refusal itself
   stays, and the dead end goes. The note is conditional on the refusal
   (entry `Ramp` or `Helix` **and** a `Crossing` in `warns` - the
   condition is the refusal, not the entry kind alone), it rides the
   toolpath's notes so the Issues card and the operation page carry it
   (the refusal window reads the findings only and does not show the
   note - the 2026-12-30 review's SHOULD-FIX; the refusal window is a
   follow-up), and it names the Plunge entry. **Dropped:** the post-as-main
   route.
   **Pin:** `the_ramp_entry_refusal_names_the_plunge_way_round` rebuilds
   the reviewer's job (`generate_blocker(entry)`), asserts the premise
   (the job is refused with `Crossing`), the way-round note on the Ramp
   row, and no way-round note on the Plunge control row. `entry_of`
   becomes `pub(super)` for the arm.
2. **SF-C (top_stock.rs:73): the note text changed; this supersedes the
   Round-4 section's item 4** ("recorded, not changed" - the review now
   orders the text change). The note named the reading "the stock box
   top" while the figure is the highest box corner of **stock and part**
   in the plane's frame (with the stock box wholly under Top and the
   part over it, the corner is the part's). The text now says: "... the
   operation's top Z{top} is below, **up to the box corner of stock and
   part**, Z{remaining} along the tool axis - {bite}; the move-level
   rapid law judges each entry; raise Top or face first". The figure
   itself is unchanged (the same corner, now named as it is).
   **Dropped:** the review's other option, reading the travel region
   and the carried stock (a larger change to what is measured).
   No pin asserts the old phrase (the `Top below stock` prefix is
   unchanged; the only other "stock box top" in the tree is a comment at
   `crates/sim/tests/reach_laws/leaning_holder.rs:271`).
   **The example follows the text:** `examples/guide-multiaxis.camproj`
   is rewritten with the same tool as the Round-4 section's item 2, so
   the saved cache carries the current note text. The rewrite's own
   measurements, taken in one run before the write and after the reload
   (a temporary in-crate probe; the probe is removed before this
   commit and is not part of this push, the builder is the ui demo
   builder verbatim):
   - the written file differs from the pre-rewrite file in **one line
     only**: the note text ("... is below the stock box top Z11.114 ..."
     becomes "... is below, up to the box corner of stock and part,
     Z11.114 ..."); no stamp, move, warning or other field changes;
   - the stamps are unchanged: the note text is not an input of the
     stamp, so the Round-4 section's item 2 stamps stand (Swarf1
     13410143575352607845, Indexed Face1 1082597276620123815);
   - the rewritten file reloads with empty notes;
   - `indexed_guide_preserves_legacy_basis_and_path` passes on the
     rewritten file: the moves are identical (kind, feed, arc, rotary,
     every coordinate and axis within 1e-6) and every warning matches.
3. **SF-D (contour_wall_ramp.rs:270): the mutations now have kills, or
   a record of why none can.** The review names M3b, M4a-c, M5 and N1:
   - **M3b killed** (the fresh band's ramp reads `entry_top()` again):
     `the_ramp_to_depth_of_a_fresh_top_stops_over_the_carried_stock`
     (motion, `entry_links/contour_band_start_stock.rs`) - a Ramp entry
     with `ramp_to_depth` on a fresh top, stock Z 35 and Z 30, the
     deepest rapid before the first feed must stand over the carried
     stock; the mutant ends 8 mm / 3 mm in stock and goes red. The
     premise assert (no "cannot stand" note) keeps the row honest.
   - **M4a killed** (the note guard loses `stock_aabb.is_some()`):
     `the_tilted_frame_with_no_stock_carries_no_frame_note`
     (app) - no stock declared at all: the tilted frame reads the
     part's own corners over Top (Z 28.093 at B 10), and the mutant
     would name that corner as the stock's; the row asserts no note,
     with the upright stock-less control beside it.
   - **M4b killed** (the guard loses `rapid_at_stock_cap`, i.e. the
     tilted condition): `a_zero_angle_tilt_carries_no_frame_note`
     (app) - a zero-angle `Tilt` states an upright frame (the
     code-verified reading of `TiltedFrame::from_angles_versioned`:
     `angles_to_axis([0,0,0])` is the world Z); the rapid law keeps the
     entry's top and no frame note stands even though the stock box
     (Z 30) stands over Top (Z 25); the upright control carries its
     note.
   - **M4c recorded, unreachable:** the section condition of the guard
     distinguishes the note's kinds; every kind that carries a tilt is
     Mill2D (VCarve confirmed at `kinds.rs:2299`; the Mill3D kinds
     Finish3D, Deburr and Contour5D carry no tilt), so inside the
     tilted arm no reachable input distinguishes the condition. A
     mutation there turns no test red because no test can: recorded
     like NIT-E below.
   - **M5 recorded, unreachable:** the note filter's skip branch
     (`*z > top + Z_TOL` false) never runs in a reachable row. The
     measured refusal at Top Z 30 ("nothing to machine: no material at
     z = 30.000 - the source spans Z-3.473 to Z26.357") caps Top at the
     part's world span; the note's corner reading stands at or above
     the part's own frame corner (Z 28.093 at B 10, the measured
     reading on the stock-Z-20 row under Top Z 25) - above every Top
     that generates. The mutant and the real code write the same notes
     on every reachable input, so no test can kill it; the designed row
     (Top Z 30, stock Z 20) does not generate at all. Recorded like
     M4c and NIT-E.
   - **N1 killed** (the note never says "above the stepdown"):
     `the_tilted_first_level_names_its_engagement_over_the_stepdown`
     (app) - the over-stepdown row pins the word "above" itself
     (`named > STEP` and the note's "above the stepdown"), so a note
     that never claims the relation goes red.
4. **NIT-E (stamp_9114.rs:88): recorded, not changed.** A Drill has no
   tilt, so the assertion holds with or without the section condition;
   removing the condition turns no test red, and the Drill stamp path
   never reaches the frame note. Recorded as the review asks.
5. **NIT (contour_tilted_entry_stock.rs:307, the first-row misnomer):**
   the same finding the pre-read raised; fixed by the Round-4 section's
   item 3 (the pin names its own row, and the tilt helper's doc says
   the same). No new work in this push.
6. **The gate record (this push).** `cargo xtask gate quick --base origin/main`
   on the final committed plan (origin/main `69dc748143`): 219 steps planned,
   219 ok, 0 failed, 0 stalled, wall 65.9 min, EXIT=0 at 2026-12-30T15:05:02Z.
   The step count is 219 because main moved: the diff now selects the suites
   that main's new changes touch as well. Key rows: clippy `-D warnings` ok
   (100 s); site tests `Ran 224 tests in 7.775s, OK` (9 s); `ui lib (named
   readers)` ok (224 s); `xtask gate map pin` ok (2 s). The full per-step
   table goes in the PR comment (the pre-read's finding 4).
