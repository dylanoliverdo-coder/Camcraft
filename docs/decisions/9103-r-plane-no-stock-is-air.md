## #9103 - A turned setup's "no stock" prior reading is air, not a refusal at -inf

**Decided.** When the turned prior grid reads minus infinity under a drill
disk - the grid's own "no source cell here" sentinel - the drill R-plane law
chain reads it as air: `cut_by` (drill_top.rs) cuts a finite raw stock height
away (the result is `None`, no material stands), and the stock and the hole's
mouth fall to "nothing here". The law then judges the part and the mouth
alone. An unknown prior (`None`, a NaN) stays the raw stock, never air. A
non-finite raw height (a NaN, or the +inf a corrupt facet reads) is not cut
away: the laws still refuse it. A refusal names a non-finite top in words
("not a number", "plus infinity", "minus infinity"); no message of the
R-plane law prints "-inf" as a number any more.

**Why.** The sentinel is a confident reading, not an unknown one: a cell
holds it only when its inverse-rotated AABB (with a one-cell halo) falls
fully outside the source grid's footprint, and a disk reads `Some(-inf)`
only when every covered cell holds the sentinel. The source grid spans the
original stock footprint and earlier operations only remove material, so
outside that footprint no stock stands and none can appear. In the issue's
job the carried stock mesh is read in a frame where the hole's disk meets
the raw block, while the prior grid - inverse-rotated, and authoritative
("the stock stands no higher than it") - reads no stock at all. Air is the
one reading that lets the hole beside the block generate (Done 1) while a
hole over standing stock is still refused with its real top (Done 2), a
non-finite top still refused (Done 3), and no message showing "-inf" (Done 4).

**Dropped.** To read the sentinel as unknown (`None`) in `cut_by`: the raw
stock (Z 30) then stands above the R plane and the hole beside the block is
refused with "stock top Z 30.000" - Done 1 fails.

**Dropped.** To fix the reading in the simulation (`visit_disc_columns`,
`rotated_z_conservative`): that changes verify's meaning for every prior
reader outside the drill law - a wider blast radius, and verify's own rapid
law may legitimately want the sentinel.

**Dropped.** To filter the sentinel in `PriorRead::surface`: the same
"unknown" failure as the first option, and `surface` is shared with
`material_tops` (Auto's cycle choice), where NaN already means "nothing
stands over a hole".

**Dropped.** To harden the refusal message only: the refusal stays, with
better words - Done 1 fails.

**Noted, out of scope.** A degenerate user input (a mouth of minus
infinity) is refused and now named in words ("minus infinity"), pinned in
`drill_top_tests.rs`. The other prior readers (bore_ahead, turning_rapids,
tap_entry) read the grid directly and are unchanged; if the sentinel ever
reaches one of their messages, that is a separate issue. The carried stock
mesh's frame (it meets the disk where the inverse-rotated grid reads no
stock) is a real mismatch, but the prior is authoritative for the drill
law, and re-framing the carried mesh is a larger change than this issue.

**Noted, the integration fixture.** The pin `r_plane_turn_9103.rs` models
the issue's job, with the part a 60 x 20 x 30 boss inside the 100 x 40 x 30
stock (a raw block with a milled shape - the normal job). The stored-hole
law (#6853, `crates/motion/src/drilling/stored_solid.rs`) judges the part
model over each stored hole's entry and refuses with its own message before
the R-plane law runs; a part the size of the stock covers the Done 2 hole,
so an integration-level refusal of this law could not be reached at all.
The boss lets that law pass at the hole, so the refusal comes from the
R-plane law itself ("stock top Z 30.000"). The pin does not exercise post:
the issue's Done 1 is Generate-level, and the fixture's opening cuts 1 mm
below the part bottom, which the post-time gouge check flags on the
Opening op - a fixture artifact, not this law.

**Cost to change later.** Small: the air arm of `cut_by` and the word table
of `r_plane_clear`. The grid's sentinel stays as it is.