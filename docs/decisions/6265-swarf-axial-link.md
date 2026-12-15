## #6265 - Swarf posts the open tube: the axial link and the station split

**What was decided.** Two passes are added to the swarf close
(`multiaxis::swarf::pose_and_link`), between the link law and the guards.
Neither changes a guard: `guard_turns` and `guard_between` (#6232, #6264)
run after them as before, with the same tolerance, the same rapid model and
the same tool stack.

1. `stamp_slide::slide_links` (after `link_swings`, before `lift_turns`).
   Each run of moves between two feeds that holds a move the guard's proofs
   do not prove (a rapid turn is judged as `lift_turns` will pose it) is
   replaced by the axial route, if each move of that route is proved by
   the same proofs: a stand-off of 1, 1/2 or 1/4 ball radius along the
   contact normal, a slide back along the outgoing tool axis until the tip
   is past the part's farthest vertex along that axis, the swing to the
   mirror point of the entry (lifted by `lift_turns` where it is not proved
   where it stands), the slide in along the incoming axis, and a plunge
   along the entry's contact normal onto the cut's start. A slide or a
   stand-off that crosses the axes runs as 1, 2, 4 ... 32 equal rapid legs,
   because the rapid model of #6264 lets each rapid run as a dogleg inside
   the box of its ends. Where no route proves, the old moves stay and the
   guard refuses them by name, as before.
2. `stamp_split::split_turns` (after `lift_turns`). A straight leaning feed
   whose swept flank is not proved (the 1 to 4 micron cuts near the tube
   rims, where the pose turns 2 to 3 deg) gets one station on the straight
   line of its two ball centres, at 1/2, 1/4, 3/4, 1/8 or 7/8, under the
   pose of its end or of its start, if both halves are proved. The ball
   centre stays on the plan (the pivot law).

On the open tube of `ruling.rs` (lead 15 / lag 0, lead 15 / lag 10 clamp
45, lead 0 / lag 0, and the 1- and 2-pass ladder), swarf now posts. Before,
the guard refused 109 moves on lead 0 (75 retracts along the normal through
the wall, 10 rises and 2 descents after them, 13 re-entry plunges, 9
feeds). After: 245 links take the axial route and 9 feeds are split, and
an independent reader (`tests/multiaxis/swarf_tube_posts.rs`) finds no
column of a leaning move in the tube's exact surface.

**Why.** Retract and re-approach along the tool axis is the standard 5-axis
link: a slide along the tool's own axis sweeps only the start column, which
the stamp already proved. In a bore, the contact normal and world Z both
point across the bore into the far wall. A pose law change (smoothing) was
not needed for the rim feeds: one more station is enough, and it keeps the
plan's balls.

**Dropped.** (a) Making the slides feeds (G1, one move each). The test law
of `ruling.rs` reads each non-rapid end ball on the plan, and a feed retract
is slow. Rapid legs keep both. (b) Retract along the normal by a shorter
length. In a bore the normal crosses the bore whatever the length. (c) A
smoothing filter on the pose law near the rims. It changes every pose, and
it needs its own proof.

**Not covered.** The twisted blades of `swarf_ruled_flank.rs` and the 170
deg blade of `swarf_between_ends.rs` are not pinned as posting here. The
two passes run on them too, and the guard still refuses a move that no
route proves. The first program entry (no feed before it) and the last
retract (no feed after it) are not rerouted.

**Cost to change later.** The two passes are local to the swarf close and
are fed by the proofs of `stamp_between` and `stamp_rapid`; a change of
those proofs changes what the passes accept, never what the guard accepts.
