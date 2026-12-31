## #10214 - The cut of a closed DXF chain stays clear of the other contours of its drawing

**Decided.** A 2D Contour on a DXF reads each path of a closed chain against the
other closed contours of the same drawing, picked or not. Each plunge, lead, link
and pass in the material stays the tool radius away from them.

- A path that is clear is kept as it is, move for move.
- A path that enters a contour is planned one more time. The tool radius round
  each contour near the path is taken out of the air that the entry, the leads and
  the links can use. The ring itself does not move.
- If the second path is not clear, the operation refuses. The refusal names the
  contour, says if it is not picked, and gives the ways out.

**Why.** The room of the entry came from the picked chain only. The default
Plunge entry on the inside goes to the open middle of that room, and in a window
with an island that is the island. Verify had no finding, because the drawing has
no solid to read.

**Which contours count.**

- A contour that is not picked always counts. The drawing shows that something is
  there, and the operation does not know what.
- A ring that is cut Inside does not count for a ring round it that is cut Inside
  too. What stands in a counterbore is waste.
- The cut's own wall drawn a second time, and a contour round the whole air of an
  inside cut, do not count.
- Only the same drawing counts. Two drawings have no nesting between them.

**What refuses now, and posted before.** The pass itself is read too. So an
outside cut whose neighbour is nearer than the tool diameter refuses: two parts
with one common line, or a sheet frame on the edge of the part. The old path cut
into the neighbour. The ways out are a smaller tool, or a drawing without the
frame.

**Two chains of one cut.** In the gap between a window and its island, the lead of
the island can cross the entry of the window. Verify holds the post for two feeds
that cross. So a later chain with such a neighbour is planned again with the feeds
of the earlier chains fenced off too. If that gives no better path, the first one
stays, with its hold.

**Saved paths.** The stamp of a contour that has such a neighbour has a new salt, so
its old path reads Stale one time. A plate with its holes keeps its stamp. The test
is the nesting only, not the distance: two parts that are far apart read Stale one
time also.

**Dropped.**

- A refusal alone, with no second plan: the job of the issue has room for a safe
  entry, and its user has no other way to cut the holes in one operation.
- The fence in each plan from the start: it can move the entry of a cut that was
  clear, and it costs region work for each pair of contours in a large drawing.
- "Do not touch" for these contours: it refuses drawn chains, and it guards the
  shank and the holder over a solid, not a line.

**Not in this change.** 2D Chamfer, plasma and laser also resolve only the picked
chains. The issue measured 2D Chamfer clear in its drawing.

**Cost to change later.** Small. The rule for which contours count is in
`contour_sketch_clear.rs`, and the check and the fence are in `contour_keep.rs`.
