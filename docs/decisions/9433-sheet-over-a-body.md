## #9433 - A sheet on or close to a closed body is an open mesh

**Decided.** `pick/winding/sheet.rs` asks more, with two rules. They replace the
one test of #9414 and hold each row of it.

1. **More places, and a way with two legs.** A facet is asked at places some 5 mm
   apart, not at its middle only. When no straight way is free, a way goes half of
   the free distance along the normal, and then along the facet or an axis.
2. **The facets on a line are counted.** On a line through closed bodies, each
   facet is one end of a piece of solid, and the other end is at a different
   place. So the facets at one place are never more than all the others together.
   With a plate directly below the sheet there are three facets at the sheet and
   one at the bottom of the plate: no set of closed bodies gives that.

A line that passes an edge, has an odd count, or has facets at the start that are
not parallel says nothing. A place with one facet only is no sheet and is not
asked further.

**Why.** A sheet with a plate below it, a pad below its middle, or a lid over a
part of its gap was read as closed. A Drill then went at rapid into the block and
the job posted. No rule replaces the other: the plate a little below needs the
first, the plate directly below needs the second.

**A mesh that is held now and was not before.** A wall that is there three times on
one block, or four times between two blocks: a patch with two sides and no
thickness on a wall. #9414 pinned these two as closed, and the issue asks that such
rows stay closed. The mesh cannot show if the patch is a drawing fault on a solid
block or the floor of an open sheet, and the second reading is a rapid into stock
that posts. So it is held (Prime Directive). The way round is a box or a cylinder
as the stock, or a repaired mesh. Closed bodies alone never give such a wall.

**Considered and dropped.**

- The first rule alone, with "directly below" as a named limit. It keeps the two
  rows closed, and it leaves the unsafe job.
- Three more places near the corners of each facet. On a large floor the part
  that they miss is wider than a tool.
- Equal facets counted each, always. A mesh that is closed only with equal facets
  counted one time is read in that way here too.

**One place on a small facet.** A facet with no side longer than 4 mm is asked at
one place. That place is close to the middle, not at it: the exact middle can lie on
the other diagonal of an equal wall behind it, and a line through an edge says
nothing. So a floor in cells of 2.5 mm on a plate with the other diagonals was
missed in each pose. The facets at the start are read up to the tolerance before and
behind the place, because the rounding of a turned mesh can put all of them behind.

**No distance between the two rules.** The second rule reads facets up to the
tolerance (0.001 mm) as one place. The second leg starts at each larger distance,
and the way is then thinner than the tolerance where the distance asks for it. At
first it started at four times the tolerance, and a plate 0.0011 to 0.0039 mm below
the sheet posted. A wider place in the second rule was dropped: it holds a closed
plate of 0.0011 mm that is there two times.

**Time.** A mesh with two facets on each edge still pays nothing. The time follows
the number of places that have two facets or more, not the number of facets. So a
mesh that is there two times is slow, and one with large facets is slower for each
facet. #9477 measured the numbers again (release build, a Mac with other builds):

| Mesh | Facets | Time |
|---|---|---|
| `qa-q01-plate.obj`, two times | 4 136 | 7.6 s |
| `hole-work.obj`, two times | 9 984 | 6.1 s |
| ball, two times | 28 320 | 1.2 s |
| ball, two times | 155 680 | 7.8 s |
| each of the two models, one time | 2 068 and 4 992 | 0.2 s |

This is a wait for a rare mesh, and the answer is kept for each mesh content. A limit
on the places for one mesh can follow; a mesh over that limit must be held.

**Known limits.**

- A sheet directly on a plate, with one more body under or over it on the same
  line, read as closed here. #9477 holds it, and it replaces the second rule
  (`9477-sheet-on-plate-over-table.md`).
- The part of the gap that is open must have a place in it. The places are some
  5 mm apart, on a facet of more than about 12 000 mm2 or on a long thin facet
  they are farther apart.
- A body that is not thicker than 0.001 mm at a place that is asked reads as a
  sheet there. A wedge of 1 degree with strips of 0.05 mm at its edge is such a
  body (a pinned row). The job is held; nothing unsafe posts.
- The limits of #9414 for a roof, a bent hole, a curved sheet and needles stay.
- It is not known if a real exporter writes such a mesh. The rows are synthetic.

**Cost to change later.** Small: one function behind `open_at`.
