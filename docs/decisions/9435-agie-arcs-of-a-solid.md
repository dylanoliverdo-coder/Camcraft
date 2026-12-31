## #9435 - AGIE: the round corners of a window in a solid are written as arcs

**What was decided.** The AgieVision post reads the arcs of a die opening in a
solid with the same function as the Wire Contour (`wire_edm::model_arcs`), and
gives them to the writer of the DXF openings. Arcs come first. Where that writer
refuses them, the post uses the facets as straight walls, as before.

**Why.** The post took the facets of the mesh as the outline. A facet of an R3
corner is about 0.3 mm long, and the check for two rough corners needs about
1 mm. So each window with round corners was refused, also when its drawing
posted.

| Question | Choice | Why |
|---|---|---|
| Points that are not on the ISO grid | Rounded to the grid of 0.00001 mm, then checked exactly | A mesh has its corners to about 0.000001 mm. The writer refuses each arc whose radii or tangents are not exact after that |
| An opening whose arcs are refused | The straight walls of its facets, with their own checks | Some of these post today. A refusal gives the two reasons |
| Two openings in one plate | Not changed: straight walls only | The writer of a group has straight walls only. A refusal says so and names the drawing as the way round |

A window in a solid that is not convex now posts too, when its arcs are read:
the writer of the DXF openings has the checks for it (#3178).

**Dropped.** A smaller clearance for short facets in the spacing check: that
check keeps the rough passes of two corners apart.

**Cost to change later.** Small: `agie_solid.rs` and `posting_agie_solid.rs`.
