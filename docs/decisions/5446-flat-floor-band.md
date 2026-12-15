## #5446 - A flat floor level stays on that floor

A flat up-facing face still adds the level `face + stock to leave`. The
ladder cuts that level only on the face grown by the tool radius plus the
radial allowance. Stock past the part and the floor round a raised
feature wait for the next regular plane, so that plane keeps its full
stepdown there. A regular ladder plane
within that same allowance below the flat gives the band to the flat level
and keeps the stepdown on the rest of the region. A flat that lands on a
ladder plane stays one full level.

The Z list is the floor discovery's list. A refresh onto main keeps the
#5795 predicate in that discovery: a face whose corners differ by at most
1e-6 mm, and a floor within 1e-3 mm over Bottom Z when the allowance is 0.
This issue adds no level of its own. The area limit lives in the ladder, which already
holds each level's target, so the level-count tests and the rotary
air-split ladder (it does not discover flats) stay as they are. The band
is the reach `tool_fit` insets, so the cutter centre fills the face.

Dropped: keeping the area outside the bounds of the part section under
the flat on the flat level. On a raised rib or post that area is the
whole open floor, so the flat level was again a full lap, 0.2 or 0.3 mm
over the next plane (#5446 review, the rest catalog plate). A band level
enters as each other closed level: the ladder's entry law, and the
cleared plane of the last whole level for the rapids.

The band keeps the air beside the stock too: the footprint outside each
stock outline the run knows (the air band of #1950 and #5445). No stock
stands there, so it adds no lap. It keeps the entries that the whole
level had: a face mill that may not plunge into stock enters a flat level
from the air, and restarts its parted rings there (review of edc606e1).
Dropped: a separate access corridor from the air to an inner band. It
would cut stock that the band does not ask for.

A shell run (the offset shell) keeps each flat level whole, as before
#5446. A shell level dips up to one stepdown under its plane where the
part is lower, and that holds only where each plane above cleared the
region. Under a band the next plane then took two stepdowns plus the
stock over the band in one plunge (the 70 mm stock of the #1774 pin:
a 6 mm plunge against a 3 mm stepdown, review of edc606e1). A shell
level is not a lap at the flat height: it follows the relief down.
Dropped: a dip floor per column from the last whole level. It needs the
cleared height under every point, which the ladder does not hold.

The ladder hands its regular step to the band law with the Z list
(`cut_levels` takes the same step). Guessing the ladder back from the
heights failed when the flat levels fell on the planes of a finer ladder:
Z-2.5 and Z-7.5 between the 5 mm planes read as a half-step ladder, and
both flat levels then cut the whole region (review of edc606e1). The
rotary air split hands no step and gets no bands.

Dropped: deleting the nearby ladder plane. The rest of the region still
needs that step. Dropped: hanging a polygon off the Z list. Callers that
only want the heights would all grow a region argument.

The band is one allowance wider than the tool's metal, so a deeper plane
can leave a ring about that wide uncut around the face. Cutting the ring
would be the second lap this issue refuses. Narrowing the band to the raw
face would leave the rim of the floor uncut. The deeper plane subtracts
that band from the cutter centre after the one tool inset. Subtracting it
before the inset would inset twice and leave a ring two allowances wide.

A flat band does not clear the whole region, and neither does a plane that
gave a band up. The ladder keeps the previous whole-region plane for the
next entry, so that entry does not rapid through stock the band left
standing.

Reading of `app light: offset_pass_start` on the reworked head (the fig8
3D Pocket, Inside; the heavy twin reads the same row for Outside):

| Reading | Pinned (main) | This PR |
|---|---|---|
| lifts / re-entries | 98 / 98 | 151 / 151 |
| leave (centre out of the one-level reach) | 68 | 2225 |
| entries: column / solid | 2 / 98 | 1 / 152 |
| solid by kind: ramp / helix | 7 / 91 | 7 / 145 |
| over the engagement limit | 123 | 274 |
| worst / full width / fallback | 180 / 5 / 1 | 180 / 5 / 1 |

The head before this rework (edc606e1) reads the same row, so the change
comes from the band law, not from the air or the ladder step. Each band is
its own island, entered by its own helix, so the solid entries and the
lifts grow. The levels that a band leaves standing keep the entry law of
the last whole level, so they do not read the band's plane as cleared. The
measure judges one level against a reach in XY (the stock grown by the
radius, less the part grown by the radius). A band level runs over the
face it cuts, inside the grown part outline, so its feeds count as
`leave`. The light step does not read the 3D verify on fig8, and this
rework did not read it there either; the quick gate's suites read it on
their own parts and stay clean. Not traced feed by feed:
the 30-fold rise of `leave` and the rise of `over`. The pinned table of
`fig8_pocket_3d_readings_of_the_old_planner` is not changed here. The
heavy lane reads red until a reviewer accepts the new table or the band
law changes.
