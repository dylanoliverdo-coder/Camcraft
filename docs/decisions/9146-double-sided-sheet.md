## #9146 - a fixture drawn on both sides is a sheet when the second copy uses other facets

**What was decided.** `FixtureMesh::has_sheet` has two tests now. The first
is the one of #9034, not changed: a facet that is there in the two windings,
with nothing solid on either side. The second is new: a whole shell (facets
that hang together by their edges) with nothing solid on either side at more
than half of its area. Its samples stand 0.002 mm off the centre of each
facet, or the pad reach of the mesh when that is larger. That crosses the
0.001 mm skin of the smaller copy, and it stays inside a closed solid of
0.02 mm. The post already names a sheet as not judged. The other diagonal
and the 0.001 mm smaller copy now take that path.

**Why.** The pair of corners missed both of those copies, and the job posted
with no word. The pad reach alone closes the other diagonal, but the
0.001 mm copy stays silent: the sample lands in the gap, which reads as
steel.

**Considered and dropped.**

- One empty facet decides for the body. This was the first version of this
  change. The steel under a facet beside a sharp edge can be thinner than
  0.002 mm: 13 of the 117494 facets of `interface_plate_y.step` and 4 of the
  10260 of `twisted_flank.step` read as empty, so two sound solids were named
  as not judged.
- Each facet of the shell must be empty. A sheet that stands on a plate has
  the steel of the plate under its foot, and would be silent.
- The 0.001 mm row under "Limits" of #9034. The issue asks for that row named
  as not judged, or refused.
- A refusal in `FixtureMesh::build`. The double shell is closed, and the gate
  already has the not-judged line for a sheet.

**Limits.** These are still silent:

- a second copy that is smaller by more than 0.002 mm, for example 0.003 mm:
  the sample stops in the skin, which reads as steel;
- a sheet with other facets that has steel beside half of its area or more,
  for example between two plates, or that shares an edge with a larger sound
  body.

A closed solid that is thinner than 0.002 mm at more than half of its area
reads as a sheet. On a mesh whose pad reach is larger than 0.002 mm, that
reach is the bound. An open mesh still fails to build, and is not judged
without this test. No import was found that makes such a mesh, so the issue
stays P3.

**Cost to change.** The second test in `sheet.rs`, and its pins.
