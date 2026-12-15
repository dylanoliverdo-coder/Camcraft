## #6138 - 2D Contour and 2D Pocket: lower-level ramp and helix entries rapid only to the plunge height over the floor above

**What was decided.** A lower level of a 2D Contour (outside side: ramp
entry; inside side: ramp, zig-zag ramp, arc and helix entries in an opened
column) and of a 2D Pocket (ramp, zig-zag ramp, helix and arc entries, and
the ramp or helix level transitions) that lifted to a link plane `tz`
(clearance or the retract plane) plans its descent from the floor of the
level above plus the plunge height, capped at `tz`. The rapid down stops
there; the arm (ramp, zig-zag, helix) runs the rest as a feed. This is the
2D form of the #3671 rule for 3D Pocket (`(top + plunge_height).min(link
plane)`).

- One start plane for the class (review of #6184):
  `start_plane::lifted_from(prev_z, tz, plunge_height)` is the one function
  that the pocket ladder, the contour's wall ramp and its bore side call;
  `start_plane::lifted_ramp_top` is the one start of a lower level's ramp
  to depth; `start_plane::lifted_or_fed` is the one stand-in of the two
  contour sides.
- 2D Pocket: `lifted_from` gives the start
  plane to `descent::plan` (`push_lifted`) for the Clearance and Retract
  level links, and for a keep-down link whose stay-down feed was not proved
  and lifts to the retract plane (the plan is made again from the lifted
  plane). A proved keep-down link (the tool stays on the floor) and the
  first level are unchanged. `descent::descent_from` is unchanged, so pass
  restarts (whose `from` already holds the plunge height) do not get it
  twice, and a ramp to depth keeps its start over the top.
- Crossing stand-in: the band between the floor above and the plunge height
  over it is cut air, but an arm that runs through it can cross an earlier
  entry of a different shape in that band (seen: a non-centre-cutting tool,
  helix stand-ins on level 1 and a ramp transition on level 2), which the
  verifier's Crossing law flags. Where the lifted plan crosses and the plan
  from the floor does not, the arm starts on the floor above as before and
  the band over its start is fed straight down at the plunge feed, named
  (`entry: a descent from the plunge height over the level above crosses an
  earlier entry or does not fit - fed straight down to the level above
  first`, one text for every 2D entry). The rapid still stops at the
  plunge height.
- Stand-in also where the lifted arm does not fit (review of #6184): where
  the lifted plan stands down (a substituted dive, a named fallback or a
  refusal) and the plan from the floor does not, the same stand-in runs
  (seen: a ramp at 1 deg with a 1 mm leg limit dived on every level). After
  the stand-in's feed to the floor, no rapid may end under the start plane
  again (a re-routed helix would): then the lifted plan stands and the
  verifier names any crossing it makes.
- 2D Contour: `wall_ramp` caps a lower level's start at `tz` (the tool
  stands there after the level lift) and adds the plunge height to the
  floor above. With ramp to depth a lower level ramps from the top of the
  cut plus the plunge height, capped at `tz`, as the pocket does; before,
  the cap at the floor above made it the same rapid to the floor. The
  same crossing stand-in applies: where the lifted ramp crosses the ramp
  of the level above (common with an arc lead, whose helical ramp of each
  level rides the same arc) and the ramp from the floor does not, the ramp
  starts on the floor and the band is fed straight down at the plunge
  feed, named (the same note).
- 2D Contour, inside side (`contour_bore::bore_entry`): a lower level in a
  column that an earlier descent opened starts its ramp, zig-zag ramp, arc
  and helix at `lifted_from` (before: on the floor above), through the same
  `lifted_or_fed` stand-in. The first level and an unopened column (#2004)
  are unchanged; the plunge entry already stopped its rapid at the plunge
  height.

**Why.** The Prime Directive: a rapid that ends on the floor above with no
margin turns a small tool-length error, a chip or stock to leave into a
rapid into material (#6138, a real-machine report). The plunge entry
already stopped its rapid at the plunge height over the material top.

**Considered and dropped.**
- A rapid to the plunge height, then a straight feed down to the old ramp
  start on every level (no change of the ramp's shape): it breaks the pinned
  ramp-angle laws (every descending feed of a ramp entry within the angle,
  an axial move only as a named stand-in at the plunge feed), so it is kept
  only as the named crossing stand-in above.
- Adding the plunge height inside `descent::descent_from`: the pass-restart
  path passes a `from` that holds it already (it would be added twice), and
  `descent.rs` is at the 400-line limit.
- Applying `links.approach.feed_start` to ramps and helixes: #4720 keeps it
  a plunge-only setting.
- Not changed here: the outside Contour's arc entry rapids to the stock top
  on level 1 (a first-level fact, not a level link; reported for its own
  issue).
- Changing the verifier's Crossing law to treat the band as air: a verifier
  law change, out of scope.

**Cost to change later.** Small: `start_plane.rs`, `push_lifted` in
`ladder_links.rs`, and the callers in `contour_wall_ramp.rs` and
`contour_bore.rs`. A lower
level's ramp or helix is longer by the plunge height, so a short lead or a
tight pocket can reach a named fallback where it did not before. The
path-kernel baselines `kernel_{bore,circular,contour,slot}_*.cl` moved with
this change (`kernel_contour_inside_helix.cl` with the review round), and
so did the app golden `circular_ring_arcs.cl` (each level's entry rapid
2 mm higher; the last level takes the named stand-in), which the earlier
head left stale.
Pinned by
`crates/motion/tests/entry_links/level_entry_clearance.rs`.

**Stamp (review of #6184).** `GENERATOR_OUTPUT_VERSION` goes from 6 to 7
(the #3704 rule at the salt): the generator's emitted moves change, so a
cache saved with the old low entry rapid reads Stale once and clears on
regenerate. The committed example caches move with it, as at the #5781,
#5640 and #6048 bumps: the catalog caches are rebuilt (`cargo xtask
catalog`), the three first-part projects are rewritten with WRITE_GOLDEN,
and the pins of `deburr_cache_stamp`, `wire_stamp` and
`open_chain_side_compat` are captured again.
- The catalog rebuild moves one program, `adaptive-pocket.nc`, which the
  earlier head left stale: one lower-level helix entry of its 2D Adaptive
  (which walks its levels through the same `ladder_links`) and one of its
  2D Pocket now rapid to Z11, 2 mm over the Z9 floor above, instead of to
  Z9. No other catalog `.nc` moved.
- The rebuild writes the save path of #5574: a cache above 5000 moves is
  stored gzipped in `cache_gz`. `adaptive-pocket.camproj` and
  `wrapped.camproj` lagged that form and take it now (the bulk of the
  diff); `open` reads both forms.
- `first-continuous-4axis-part.nc` stays byte-identical: WRITE_GOLDEN moved
  three A words by one 0.001-degree rounding step, which
  `wrapped_nc::compare` tolerates; the drift is reverted, as at #6048.
- The earlier head's move of the first stamp of `first-router-part.camproj`
  (`18047432464991709179` -> `3726119981660543132`) had a real input:
  `2D Contour1` posts after `2D Pocket1`, and its stamp hashes the path
  signature of the cached moves of each operation ahead of it
  (`rest::ahead::digest_of`). The pocket's helix entry changed in this PR,
  so the contour's stamp moved with no change of its own parameters.

**A lifted stand-in never gets worse than the floor one (merge of main
at 22faa186c).** Main's pin `open_notch::a_short_open_notch_a_little_wider_than_the_tool_is_cut`
(#6196, #5730, #6255) wants exactly one stand-in dive on the 3.1 x 1.6
notch. On this head its second level (Z 3.5) planned from Z 7 (5 + 2 mm)
found no ramp along the first cut and dived axially at (-0.006, 10.552)
from Z 7 to Z 3.5, 1.5 mm into uncut stock; from the Z 5 floor the same
level ramps along the first cut, as on main. `push_lifted` kept the lifted
plan whenever both plans stood down.
- Chosen: rank the stand-down (none, named fallback, axial dive, refusal)
  and take the floor plan, fed straight down from the plunge height
  (`LIFTED_CROSS_NOTE`), where it is clear and stands down strictly less.
  The level now rapids to Z 7, feeds to Z 5 in cut air and ramps as
  before: one dive, the pin holds unchanged.
- Dropped: moving the pin to `dives: 2`. That would accept a real extra
  plunge into stock that the PR made, not a new reading of the same move.
