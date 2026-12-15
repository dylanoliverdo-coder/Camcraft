## #4855 - Envelope rapid out of a cut: the edge keeps that cut's engagement, and the swarf tolerance has a bound

**Decided.** On an envelope rapid out of a cut (`verify::solid::judged`,
`rapids_only`, the rapid follows a cutting move that ends where it starts,
no pose change along it, not a lift up the tool's own axis and not a
fine-bore stopped rapid), the cutting edge keeps the engagement the cut
left it with, as two allowances (`solid::engagement`, each from the gouge
tolerance up to the finish tolerance, bisection to 1e-6 mm, read from
above): the tip's, the least raise of the edge's bottom under which the
edge standing at the rapid's start enters nothing with the flank at the
finish tolerance; and the flank's, the least radial allowance under that
raise. The rapid is judged with each where it acts
(`SolidIndex::hits_lo`). Before, the edge kept the whole finish tolerance
along the whole rapid. The shank and holder keep the gouge tolerance, and
a lift up the tool's own axis keeps its column rule, both as before.

The Swarf and Advanced Swarf `tolerance` is at most
`SWARF_TOLERANCE_MAX` = 1.0 mm. A larger value is refused by field and
value (`OpParams::named_refusal`, `operation/types/swarf_tol.rs`) when the
operation is created, edited, pasted or retyped: "tolerance must be at
most 1 mm for a swarf operation (got X)". A project file is not held to
it: load and save run `OpParams::stored_refusal`, which leaves the bound
out, so a project saved with a larger tolerance (legal before) opens and
saves byte for byte. Its operation refuses by name when it is generated
(`collect_job`), with the same words, so the user reads why. MCP
`list_operation_types` states the range (`kind_ranges`, #5639).

**Why.** The issue's Expected: the flute allowance on a rapid out of a cut
is at most the engagement of that cut, and a rapid that drives the edge
deeper is convicted by the rapid law itself (`RapidInPart`), not only by
the column law (`RapidInStock`). One engagement for the whole edge (this
PR's first head) let a flank's bite on a side wall license a dive that
deep into the floor (a probe: a 0.05 / 0.08 mm wall bite
with no floor depth, then a 0.03 / 0.05 mm dive, gave only
`RapidInStock`; pinned in `envelope_rapid_depth::a_side_wall_bite_licenses_no_dive_into_the_floor`).
The solid law already reads the allowance in two places, the raise of the
atoms' bottoms and the radial penetration (`swept::pen`'s `cut_lo` and
`allow`), so the engagement is measured in the same two: a tip's depth
buys no step into a wall (pinned in `a_tip_depth_licenses_no_step_into_a_wall`)
and a flank's bite no dive. Both are scalars of
the start pose, so the rule does not depend on how the model is
tessellated (an engagement per facet was weighed and dropped below). It
can only be tighter than the #4684 budget: each is never above the finish
tolerance and never below the gouge tolerance.

The bound: the swarf tolerance is the envelope's finish budget, and the
edge's allowance on a rapid out of a cut can reach it, so the issue asks
for a stated upper bound. 1 mm is our own judgement, not derived from the
tool or the geometry: a finish budget past a millimetre is a roughing
allowance, not a finish tolerance, and the shipped example, the catalog
five-axis project and every test fixture use 0.05 to 0.3 mm. It is not a
fraction of the tool radius because the tolerance bounds the finished
surface's error, which is a property of the part, not the cutter: a 20 mm
ball does not make a 3 mm finish error acceptable, and a 1 mm ball's
finish tolerance is already bounded far below 1 mm by its own scallop.
The door is create and edit, not load: a bound added after projects were
saved must not turn a legal file into a corrupt one (release.md's
project-file compatibility); generation is where the value does harm, so
it refuses there by name.

**Dropped.** A bound by the axial drop of the rapid alone (no allowance
when the rapid moves down its tool axis): it misses a sideways step into
a wall, and it would convict a rapid that moves down and away from the
face it touched. A cap on the finish tolerance inside `camcraft-sim` for
every envelope kind (Finish3D, the 5-axis and rotary kinds): those kinds
read the same tolerance as their scallop and ladder budget, so a bound
there is a product decision for each kind. The engagement rule already
makes the rapid's allowance independent of the tolerance's size beyond
what the cut itself went into. A refusal at project load (this PR's first head): it
turned a previously legal project into `Corrupt`, a breaking
project-file change; generation refuses instead.
An engagement per facet (the start pose's penetration of each facet as
that facet's allowance along the rapid): tessellation-dependent, a rapid
at the cut's own depth onto the next facet of the same plane or surface
would be convicted. A swarf bound tied to the tool radius: see Why.

**Cost.** Two bisections, up to about 40 zero-length edge reads
(`SolidIndex::hits_lo`), for each envelope rapid out of a cut that is
judged by the rapid sweep (not a lift, not a fine-bore stop) and whose
edge touches the model at its start; three reads when it does not; one
when the finish budget is no larger than the gouge tolerance. No other
rapid pays; a lift, the most common rapid out of a cut, pays nothing.
Changing the bound later is the one constant and its pins
(`operations::swarf_tolerance_bound`, `mcp::swarf_tolerance_range`).
