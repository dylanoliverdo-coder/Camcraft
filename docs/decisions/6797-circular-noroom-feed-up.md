## #6797 - a Circular level linked at depth that cannot stay down feeds up from a ring with no room

**Decided.** When a flat Circular with a perpendicular lead-out leaves a
ring that has no room for the lead, and the level link is `KeepDown`,
`circular_exit::leave` no longer drops the fed lift. It returns it (the
switch height and the plunge feed), the walk state carries it
(`LinkState::feed_up`), and `level_link` takes it on the next level change.
If that link stays down, nothing is posted. If it lifts (the stay-down
limit, a failed link proof, no certified room), it first feeds straight up
to the held height, capped at the lift's target (`fed_retract::feed_up`),
and then lifts as before. A rapid never climbs out of the cut.

**Why.** Only `level_link` knows if the link stays down: the decision
reads the planned descent's start, the link proof against the level's cuts
and the stay-down limit. Carrying the held lift to that one place makes the
two decisions agree by construction.

**Dropped.** A predicate in `circular_flat` that copies the link proof
before the link runs. It must reproduce `prev_z`, the descent plan and the
level's cuts, and it can drift from `level_link` when the proof changes.
Also dropped: always feeding up from a ring with no room. That breaks the
stay-down link that does succeed (the link at depth must start at depth).

**Cost to change.** Small: one field on `LinkState`, one call in the
`lift` closure of `level_link`, and a return value of `leave`. Other
operations never set the field, so their paths do not change.

### Review fix: a link that stays down but whose descent climbs

**Decided.** A link at depth that is proved still posts a climb when the
descent starts above the level just cut (a ramp to depth starts over the
top of the cut, for the asked ramp and for a helix that falls back to it).
`start_plane::push_held` posts that descent: it first probes the descent on
a copy of the path, takes the top of the straight-up moves at the tool's
place, feeds the held lift up to that height (`fed_retract::feed_up`), and
then posts the descent. When the descent does not climb, nothing more is
posted.

**Why.** The probe reads the moves that each descent kind really posts
(ramp, zig, helix with its hop, vertical arc, air entry, and their named
and horizontal-arc wrappers). Thus one rule covers the whole class, and it
cannot drift when a descent kind changes how it climbs.

**Dropped.** A `start_z` helper that reads the start plane of each
`Descent` variant: it must copy the climbs that `descent::push` makes (the
helix hop to the retract plane, the arc's rapid to its top), and it can
drift from them. Also dropped: passing the held lift into each upward lift
in `descent::push`, which touches every arm for one caller.
