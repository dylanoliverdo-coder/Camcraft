## #9941 - A leaning tool is clear only by a plane that rounding cannot make

**What was decided.**

- The support point of a leaning tool takes its radial part from two cross products with the axis (`cross(a, cross(d, a))`), not from `d` less its axial part. The result is square to the axis also where `d` runs almost along the axis. Under a sine of 1e-12 to the axis there is no radial part (`ON_AXIS`).
- Each shape states its dust: the most that rounding, and the radial part that is left out, can put a support point behind the farthest point of the shape. The proof of `separated` and the lower bound of `gjk_distance_bounded` take the dust of both shapes off the gap. It is about 3e-11 mm for a radius of 31.5 mm. It grows with the coordinates, so a pair far from the origin needs a real gap also.
- A margin, a tool or a target with a number that is not finite is never clear.
- The box round a leaning tool reads the reach of the disc from the other two parts of the axis. `sqrt(1 - a_k^2)` is zero for a lean under 1e-8 and made the box up to `r * 1e-8` too small.
- No salt. The post gate, the clearance read and the way out read the fixtures live, with the path that is saved. A path that was saved with a clean verdict is judged again at each post. A saved hit in the air stays until the operation is generated again; that is the safe side. The one reader at generation only (V2 Circular) has an upright tool, and its support was right.

**Why.**

- On `main` the search could say "clear" for a leaning tool in the steel. For `d` along the axis, `d` less its axial part is rounding of any direction. Scaled to the radius, it moved the support point by up to `r` along the axis. The plane through that point proves nothing.
- The same point made hits in the air, and it made the clearance read say up to 31 mm too much.
- 1,200,000 random pairs, a judge that shares no code with the search, margin 0.05 mm at the size of 1. `main` against this change: "clear" in the steel 6 and 0; "clear" nearer than the margin 102 and 0; "hit" with a proven gap 553 (up to 10.2 mm) and 0; a clearance that is too large 54,804 and 0.

**Dropped.**

- The new flat test of `on_tetra` in the first version of #9987. With the support alone repaired, no hit in the air is left in the 1,200,000 pairs. No pair was found that needs it, so no test could hold it.
- Only the limit on the length of the radial part (the first version of #9987). It repairs the support, but the proof then still trusts the last digits.
- A new start of the search from a different direction (the idea in #9941): nothing is left for it to repair.

**Cost to change.**

- Small and local: `gjk.rs`, two lines in `distance.rs`, and the tests beside them.
