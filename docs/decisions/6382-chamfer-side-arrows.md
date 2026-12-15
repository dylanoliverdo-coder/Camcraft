## #6382 - the resolved Auto side of a 2D Chamfer is drawn on the picked rings

**Decided.** While a 2D Chamfer on Side Auto is open, each picked closed
ring carries up to four small arrows in the viewport. They point into the
ring when Auto resolved Inside and out of it when Auto resolved Outside.
A side that the user chose (Inside or Outside) draws no arrows: the page
already names it.

**Why.** The verdict is `contour_auto_side`, the memoized walk that the
properties note reads, so the arrows cannot name a side that generation
does not take. The arrow mark is the one the Boundary group already uses
for the machined side of an open boundary (`bound_include` ink, shaft plus
two head strokes), so no new visual word is made. The arrows are screen
strokes of the existing marks pass, not a new render pass.

**Frame cost.** The strokes are built once per input and kept in the
pick-highlight cache. The key is the selection outline's cache id and the
verdict. A still frame only projects them (test pins zero builds).

**Flat rings only.** A ring draws arrows only when all its points share one
Z (a horizontal ring). The arrow is built in the XY plane, so on a tilted
ring it could point to the wrong side of the true ring plane. A wrong side
mark is worse than none: a tilted ring draws nothing, and the page note
still names the side.

**Frame cost, stated exactly.** The verdict is read by borrowing the
operation in place (`try_get::<&Operation>`), then the selection memo. A
still frame builds no arrows and walks no selection. It does pay the memo
hit and the selection outline's key read, as the properties note and the
outline already do each frame; a counting-allocator pin holds the draw path
to that floor.

**One rule, the generator's.** The arrows do not copy the region law. A new
app function (`operation::selection_side::region`) returns the region that
generation builds from the selection's closed loops (`Region::new`; for a
drawn Chamfer its closed sketch chains). At the middle of each ring segment
the viz asks that region which side stands on the segment: one side only
means a cut boundary, and the arrow points to the region side for Inside and
away from it for Outside. A hole, a ring at another level, overlapping rings
that fuse, and a touching pair are the generator's own reading; a segment
with the region on both sides or on neither gets no arrow. The region is
built on a cache miss only (same key as the strokes).

**Known limits.** A setup collector whose draft equals the Chamfer's own
picks still shows the arrows: those rings are the ones this Chamfer cuts.
The region is read in the frame of the selection walk; the arrows stand in
the highlight's frame (equal for a setup without a rotation).

**Dropped.** A tint of the ring: it would hide the pick colour and fails
for colour-vision modes. A text label in the viewport: the page note keeps
the words. Arrows for 2D Contour Auto: the issue names the Chamfer; the
same helper can serve Contour in a later change.

**Cost to change.** Colour, count or length are constants in
`crates/ui/src/chamfer_side_viz.rs`.
