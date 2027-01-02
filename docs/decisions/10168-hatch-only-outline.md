## #10168 - Auto asks for a contour that stands in a HATCH that no contour draws

**What was decided.**

1. Import still cuts no `HATCH`. It now keeps the layer and the boundary paths of each one
   (`ImportSummary::hatches`): lines, arcs, ellipses and splines, in a block for each `INSERT`,
   in millimetres.
2. A boundary path is drawn when one closed chain has the same course within the join tolerance,
   on any layer. Each point of each edge is compared, not only the vertices. A closed chain that
   stands in a path that is not drawn, or crosses it, has no sure Auto side. The same is true for
   a chain that the fills go round, and for each chain in it (see below). A chain beside the
   fills, or round them, keeps its side.
3. 2D Contour, 2D Chamfer, Plasma Profile and Laser Profile ask. A Laser Profile asks for a whole
   profile too. The text names the `HATCH`, its layer and its place.
4. A boundary that cannot be read does not stop the import. It is kept as unread, and each closed
   chain on Auto asks.
5. The project file has the new key `hatches` in a profile, with the conditional version step 118.
   An older CamCraft refuses such a file. It would drop the key and cut the hole on its outside.
6. An operation that read such an Auto side gets one more entry in its stamp, so its saved program
   reads Stale. Each other operation keeps its stamp.

**Why.** The nesting knows closed chains only. A hole whose outline was lost at import is the
outermost chain, so Auto cut it on its outside with no word.

**Choices in the reading of a boundary.** Each one errs to the question.

- Edges that do not join end to end in their file order give their bounding box. A step of at most
  0.1 % of the size of the path is bridged by a line.
- The box round a text in a fill (flag 8) is no outline and is left out. A `HATCH` in paper space
  is counted only.
- A clockwise arc has its angles measured clockwise, as programs that write DXF do.
- One drawing keeps at most 200 000 boundary vertices. Above that it gets one unread boundary.
- A comparison above the work limit makes each chain that has no answer ask.

**A fill that goes round a hole and does not hold it.** One path can have a slit to the hole, and two
fills or a row of tiles can meet at it. The hole then stands in no path. So all the paths that are
not drawn are read together. From the middle of an outer chain, 90 rays look out. If half of them or
more meet a fill outside the chain, the fills are round it.

- For a chain that reads as a hole of a drawn plate, a ray counts only when the fill starts away
  from the chain, at a place where nothing is drawn. Then a window of the plate can be only the
  edge of the fill, and the chain is an island in it. The fill of a good plate starts at the hole.
- A fill on one side is never round a chain that it does not touch: a convex shape is seen in less
  than half a turn.
- A path that is fully in another drawn part of the same level is the section fill of that part. A
  path on the other side of the contour round the chain does not count either. So a drawn plate
  with a fill in pieces keeps its sides, also for an island in its drawn window.

**The words of the ways out** follow the rule of #9675 (`9675-*.md`): a text names a way out only when
it is right up to the post. An outline that is only a `HATCH` is as unknown to the cut as an open
one. With a stated side, the lead of a part in such a window goes through its wall and the job
posts (pinned in `hatch_outline.rs`). So 2D Contour and Plasma Profile name the drawing only: draw
each outline, delete the `HATCH`, then pick each closed contour in one operation on Auto. They say
that a side of one's own is not safe. 2D Chamfer has no lead and also offers the two operations. A
Laser Profile names the drawing. Each text also names the closed frame. A stated side still makes a
toolpath. The issue asked for "or to state the side" as a way out; #9675 replaced that later.
This file also replaces the known limit of #9675 on an outline that is only a `HATCH`.

**Considered and dropped.**

- A test of the fill directly beside the edge of the hole. A fill that keeps 0.5 mm away from the
  hole passes it, and the hole is then cut on its outside.
- A question for each drawing with a skipped `HATCH`. Each good plate with a section fill would ask.
- The bounds of a `HATCH` only. An L-shaped fill beside a hole would ask.
- The boundary as a contour that can be cut. A fill is not a contour, and the user did not draw one.
- A refusal of a file whose boundary cannot be read. Such files open today.

**Known limits.**

- A project from before has only the count of its hatches. It asks nothing. Import the drawing
  again to get the question. A question for each such project would also stop good drawings.
- A boundary that is a rough polygon of a drawn circle or spline, more than the join tolerance off,
  counts as not drawn. A chain in it asks.
- A fill that keeps a distance from a drawn hole looks like a window with an island in it. The hole
  asks. So does a hole that stands fully in one piece of a fill in several pieces.
- Fills on two sides of a part that has no drawn neighbours count as round it. The operation asks.
- A fill that goes round less than half of a hole asks nothing, if no part of the hole stands in it.

**Cost to change later.** Small. The rule is in `geometry/src/sketch_hatch.rs` and its folder, the reasons
in `app/src/operation/dxf_hatch.rs`, the ways out in `app/src/operation/dxf_way_out.rs`. The key in the project file stays.
