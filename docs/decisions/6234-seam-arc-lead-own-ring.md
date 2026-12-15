## #6234 - a contour lead may not cross its own ring

**Decided (unattended, issue worker):** the contour lead fit (`lead_fit.rs`)
refuses a lead-in or lead-out, at each size of its shrink ladder, that
properly crosses the ring's own walk - the same law as the room law, so
such a lead shrinks on, and where no size fits at the seam the existing
reseat moves the ring start to the middle of a long straight run. The
crossing test flattens the walk once per window and the lead per try,
tests only ring chords whose box meets the lead's, and reuses the
lead-in/lead-out crossing predicate of `contour_entry.rs` (extracted as
`chords_cross`). Touching at the seam is contact, not crossing.

**Why:** the room law lets a lead sample stand up to the slack (5 um)
past the legal center region, and that region's boundary may stand past
the fitted ring arcs too. On a tight cutter-center corner arc (a pocket
whose fillet is only slightly larger than the tool radius) the seam can
land on that arc; the 1 mm arc lead shrank to 0.125 mm, nearly the arc's
own radius, and the shrunk arc ran across the ring's closing arc. The
verifier reports that as two feeds crossing in XY. Made-up part:
30 x 20 pocket, R3.2 fillets tessellated in 3 chords, 6 mm tool, Inside,
climb, Arc lead 1 mm, tolerance 0.01 - feeds [3, 21] crossed on main
d23aee9c4. Unturned already: the work frame turn of the report only
changes which seam is chosen.

**Considered and dropped:** tightening the slack (would refuse leads on
every curved wall where the offsetter's flattening stands past the arc);
reshaping the arc lead to the ring's curvature (a new lead shape, more
than this issue needs); checking only the shrunk sizes (a full-size lead
can cross the same way). The note text stays "leaves the legal cutter
region - shrunk to"; a crossing is read as part of that room.

**Cost to change later:** local to `lead_fit.rs`; removing the check
restores the old leads. Toolpaths change only where a lead crossed its
own ring.

**A pinned refusal this changes (merge with main dd3cf7ba7):**
`solid_law_goldens::a_lead_on_the_rings_own_circle_is_refused`, added by
#862 (commit a78f977ef), pinned the R6 bore with 3 mm leads on the r = 3
cutter-centre ring as refused by the verifier's crossing law - for the
Arc lead, crossings [17, 20], [18, 21], [40, 43], [41, 44]. That is this
issue's defect on another part: the lead fit kept a lead that crosses
its own ring. With this change the fit shrinks the arc lead to 1.5 mm,
the program verifies clean, and both shrinks are named in the notes
(never silent). The test is now
`a_lead_on_the_rings_own_circle_is_shrunk_or_refused`: the Arc lead
must verify clean and name both shrinks; the Tangential lead keeps its
eight crossing pairs, unchanged - its lead-in and lead-out meet at the
seam (repaired after the fit by `contour_entry`), which this fit does
not see, so the gate still refuses it. A refusal stays a refusal.
