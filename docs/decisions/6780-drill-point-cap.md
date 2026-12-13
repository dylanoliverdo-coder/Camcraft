## #6780 - A closed drill point is read from the surface, not from the mesh

**What was decided.** The end of a bore is closed by a floor that leaves
the end plane (a drill point, a dome, a frustum) when a probe along the
axis, from inside the bore, meets past that end a facet that lies wholly
inside the bore's own cylinder and within four radii of the end
(rework 4 removes that limit). Four
probes are used, each half a radius off the axis, on the 3-4-5 bearing
and its quarter turns. One probe that hits is enough.

**Why.** The first rule of PR #6789 asked for one triangle with two rim
vertices and a third vertex more than the fit tolerance inside the bore.
A finer triangulation of the same cone has no such triangle, and the
bore then read as a top-entry through hole: the drill cut the solid
above it (Prime Directive). The new rule reads where the surface is. It
does not read how the surface is cut into facets or which facets touch
the rim.

**The uncertain case.** A cap that only some probes meet reads closed.
Closed is the safe side: a closed inner end is never a through hole from
the far side.

**Considered and dropped.**
- A patch connected to the rim by shared edges, like the planar floor
  rule. A mesh with T-junctions breaks the connection, and the bore then
  reads open, which is the unsafe side.
- Any facet that a probe meets past the end, without the limit to the
  bore's cylinder. That makes a through hole above a second wall read
  blind, which changes holes that are correct today.
- Probes at more than one distance from the axis. The planar floor rule
  probes at half a radius, and a stepped hole with a pilot wider than
  that reads through. The same distance keeps a flat step and a conical
  step on one verdict.

**Cost to change later.** One function, `point_closes` in
`crates/motion/src/drilling/mouth.rs`, and the pins in
`crates/motion/src/drilling/tests_bottom_bore.rs`.

### Rework 3 - a part that leans by less than the wall fit accepts

**What was decided.**
- The cap of `point_closes` can start behind the wall end by `FIT_TOL`
  plus the axial spread of the end's own rim (`rim_spread` in
  `mouth.rs`). The limit was `FIT_TOL` before.
- The bottom-face test of `bottom_opening_note` reads the height of the
  face on the triangle under each probe. It read the triangle's
  vertices before. The code moved to
  `crates/motion/src/drilling/bottom_note.rs`.

**Why.** The wall fit accepts a lean of `sin <= 2 * FIT_TOL / H` over a
wall of length `H`. The rim of a bore of radius `R` then spreads `s = 2
* R * sin` along the axis. On a bore wider than it is deep, `s` is more
than `FIT_TOL`. The facets of the point start that far behind the wall
end, the old limit excluded them, and the bore read as a top-entry
hole: the drill cut the solid above it (Prime Directive). The same lean
moves the far corners of a large bottom face more than `FIT_TOL` off
the mouth height, and the note was lost.

The spread follows from the fit. The measured span is `H + s`, thus `s
* (span - s) <= 4 * FIT_TOL * R`. Then `s` is below the low root, or
the wall is thin and `s` is above the high root. The leaning rim is an
ellipse, and the same fit holds it to `s <= e = 4 * sqrt(FIT_TOL * R)`.
The high root is below `e` only while `span <= 1.25 * e`. There the
spread is the full span. For each longer wall it is the low root. A
D10 bore 10 mm deep gets 0.04 mm.

**Considered and dropped.**
- The form of the review, `FIT_TOL + 4 * FIT_TOL * R / span`, with a
  limit of `0.45 * span`. It closes each case of the review. It uses
  the span as `H` and is thus below the true spread on a thin wall,
  where a triangulation with a rim vertex on the low side of the lean
  can still read open. The chosen limit is never below it.
- The full span for each bore. It is simple, but it changes the facets
  that an ordinary deep bore admits, without a need.
- A filter of the bottom-face triangles by their vertex heights with a
  larger tolerance. No tolerance fits each plate size.

**The uncertain case.** A radial hole in a curved bar that a setup turn
points down stays without the note: the wall falls away from the mouth
plane around the rim, and fewer than 6 of the 8 probes agree. On a bar
whose radius is much larger than the hole (the fall is below `FIT_TOL`
at the probes) the note can appear. The note takes the hole out of the
radial list. That is a refusal with a text, the safe side, and no
toolpath comes from it. The pins of #3555 keep their result.

**Cost to change later.** `rim_spread` and one line of `point_closes`;
`z_under` in `bottom_note.rs`; the pins in
`crates/motion/src/drilling/tests_bottom_bore_tilt.rs`.

### Rework 4 - no axial limit on the cap

**What was decided.** `point_closes` has no axial limit. A facet past
the end that lies wholly inside the bore's cylinder, and that a probe
meets, closes the end at any distance. The limit of four radii is gone.

**Why.** A probe half a radius off the axis meets a cone of half angle
`a` at `0.5 * R / tan(a)` past the rim, and the tip is at `R / tan(a)`.
Under about 28° included, the fan facets reach past four radii. The
limit excluded them, and a closed 20° point read as a top-entry through
hole: the drill cut the solid above it (Prime Directive). Each fixed
limit fails for a point that is narrow enough. A search bound must not
make an end that it did not examine into an open end.

**The uncertain case.** A through hole whose exit looks onto a part of
the same body, far away, that is meshed in facets small enough to lie
inside the bore's cylinder, now reads blind at that end. The drill then
stops at the wall end without the break-through. That leaves stock; it
does not cut where it must not. Without the limit the same facet was
in the drill's line all the time.

**Considered and dropped.**
- A larger limit, or one from the narrowest point that a drill has.
  Each limit leaves a narrower point that reads open.
- A facet that starts inside the limit and goes past it. A point cut
  in rings has facets wholly past each limit.
- A refusal when only facets past the limit are hit. It refuses the
  same bores that this rule reads closed, with no gain.

**Cost to change later.** One line of `point_closes`, and the pin
`a_long_narrow_bottom_point_is_not_a_through_hole` in
`crates/motion/src/drilling/tests_bottom_bore_tilt.rs`.
