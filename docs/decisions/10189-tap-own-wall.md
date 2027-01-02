## #10189 - A tap excuses the wall of the hole that it threads, and no other wall

**Decided.** After the core reading of a tap (`tap_core::acquit`), the solid
law runs one more time with the full tap. It reads only the facets that stand
nearer to the axis than the wall of the tapped hole
(`verify::inside_the_tapped_wall`). A gouge there stays, and it holds the post.

- **The rule.** Metal inside the wall of the tapped hole never supplies its own
  excuse. Only what is proven round by itself says how deep a side of the wall
  may stand. What is not proven holds the post, and the refusal says why and
  what to do.
- The wall of the hole is one circle, read from the model (`verify::tap_ring`).
  It is the round wall on the declared radius. If no wall stands there, it is
  the widest round wall between the entry and the floor of the hole that the
  thread can meet (not wider than the declared radius or the major radius of the
  tap). A polygon with fewer than 12 sides is not a round wall. If the model has
  no round wall there, it is the declared radius.
- The axis of the circle is read from its corners, up to 0.05 mm from the axis
  of the record. A record that is rounded to 0.001 inch is 0.018 mm off at most.
- A hole with draft is read at its narrow end. Bands that make one straight cone
  (0.003 mm) are one hole. A cone between two holes is not of the wider one.
- The post runs the same function on the same bodies as a generation: the
  source, the kept parts and the neighbour parts, and it judges the source too
  (`tap_core::own_wall_problem`). A body that comes, moves or goes can change
  which wall is the own one, so the verdict of the post is the one that a new
  generation gives.
- Each refusal names the ways round (`tap_core::ways`): stop the tap above, or
  set the diameter of the hole to its drill size. It says that diameter: the
  narrowest place that the tap passes. It is said only where the core of the tap
  fits there. The random proof does what the message says, and the job posts.
- The stamp of each tap in a tapping cycle has a salt. A tap path that was
  saved before this change reads Stale one time. It cannot post before it is
  generated again.
- The tolerance is 0.01 mm.
- The rule reads a smaller hole over the tapped hole in the same way.

**Each way in which a facet passes, and why it is proven.** There is no other
way through `tap_wall.rs`.

| A facet passes when | Why it is proven |
|---|---|
| The record is as wide as the narrowest place that the tap passes, to 0.01 mm (`narrowest`) | No metal stands inside the declared radius at all. The user named that place as the tapped hole. |
| It ends under the tap, or its box in plan does not come near the hole | The tap does not reach it. |
| No point of it is nearer to the axis than the circle less 0.01 mm | It is not inside the wall. |
| The part of each edge that is nearer stands behind the line of one proven side, at the height of that side (`Own::has_inside`) | That line is the mesh of the hole itself. Behind it is metal that the drawing of the round hole does not have. |
| An edge has its two ends on the circle and is no deeper than the proven sides at its height | It is a shorter chord of the same circle: the diagonal of two leaning triangles. |

A side is **proven** (`proven`) when all of these are true:

1. Its corners stand on the circle, not outside it. A hexagon of 6.7 mm across
   flats has its corners at 3.868 mm, so its flats are no mesh of a 6.8 mm hole.
2. It is as deep as most sides at its height, to 0.003 mm. One flat among finer
   sides (a D) is not.
3. The sides at its height are a mesh of the circle. They are fine by themselves
   (not deeper than 0.05 mm, nor than a side of an 18-gon), and as fine as the
   finest ones on the circle or with their corners on it to 0.003 mm. Coarser
   ones, up to a 12-gon, count only where they go on in the planes of the wall at
   its fullest height, and no finer wall is on the circle. No shape says if 16
   sides are a coarse mesh or a polygon, so they are the wall only where the whole
   hole is that one prism.
4. The sides at its height go round 90 degrees or more (180 for a mesh that is
   coarser than the finest one). A short slot has only a few sides near the
   circle.

One more side is proven: that of a wider round wall on the axis with the mesh of
the tapped hole, side for side. Each side is parallel to one of the tapped hole,
has the same turn from corner to corner, and stands farther out, so no metal
comes nearer than in the tapped hole itself. A flat that only hides behind a
coarse side (an octagon under 16 sides) has a different turn and is not proven.

**Why.** The ring from the core to the major diameter is the thread only in the
hole that is tapped. The core of M8 x 1.25 is 6.647 mm. It fits a lower hole of
6.7 or 7.0 mm, so the core reading dropped a true cut of 0.65 or 0.50 mm for
each side, and the program posted.

**Dropped.**

- *Compare with the declared radius only.* A hole can be declared at the
  nominal size of its thread while the model has the tap-drill size. That job
  is right, and this rule would refuse it.
- *Take the narrowest wall in the span* (the first form of this change). With a
  record at the nominal radius and a floor under the step, the smaller lower
  hole was then the own wall, and the job posted (review 1 of PR #10216).
- *Read the own wall at the post from the source and the one body that is
  judged* (the second form). With the stock as the source, the smaller hole of a
  plate that was added later was then the own wall, and the job posted. A right
  tap through two plates was refused, and a new generation did not help
  (reviews 6569552804 and 6570104904).
- *A fixed band of 0.05 mm for the points of a coarse side* (the second form).
  The band is as wide as a step of 0.05 mm in radius. On a mesh with points on
  its chords the smaller hole was then the own wall.
- *Take a wider round wall on the axis, or a sagitta of 0.05 mm, as the measure of
  a side* (the third form). The corners of a polygon stand outside the circle, so
  a hexagon was "a wider hole" and excused its own flats (review 6574363498).
- *Excuse all metal behind the outline of the tapped hole.* A flat can hide
  behind a coarse side and still stand 0.04 mm inside the round hole. The random
  proof found five such jobs in 1,000.
- *Read each facet of the model for each hole.* A box in plan now takes the facets
  near the hole first. On a plate with 64 holes the check is faster than before.
- *A list of refused shapes.* Each review found one more shape. The rule says
  what passes, not what is refused.
- *Refuse each wall below the floor of the record.* A record can be shorter
  than its wall. A lower hole of the same size would then be refused too.
- *Use `ThreadBore` of the thread mill.* Its band for a wall is 0.1 mm, and the
  two holes of the third job of the issue are 0.05 mm apart in radius.
- *Change the stock simulation.* It sweeps the tap at its core and still
  reports no gouge for these jobs. The verdict of the operation holds the post.

**Copies and tilt.** The check runs on the path of copy 1. A smaller lower hole
at a different copy of a pattern folder is held by the check of the copies
(#9434), with the full diameter of the tap. A Drill operation has no tilt of its
own. A 3+2 tap runs in a setup that turns the part, and the check reads the part
as it stands in that setup. The two cases have a test.

**A record with the diameter of the narrow hole and the floor of the wide one**
posts. The diameter names the hole, and the floor does not take the name away.
The refusal asks the user for that diameter only, so a second refusal would
leave no way out. The third form of this change refused such a job.

**Limit.** A lower hole of the same size or wider on the same axis is not
refused: the record does not say if the user wants the thread there.

Two plates whose holes are more than 0.01 mm off each other's axis are read as a
step.

A tap that was refused stays refused until it is generated again, also when the
body that it cut is gone.

Some right jobs are refused. The refusal is visible, and the diameter that it
says posts. No rule on the shape can tell them from a wrong job: 7.6 mm over
6.8 mm with a record at 8.0 mm is right if the 6.8 mm hole is tapped, and wrong
if the 7.6 mm hole is. Only the record can say it.

With each record:

- Two bodies draw one hole, and one of them has 16 sides (or sides deeper than
  0.05 mm) that do not stand in line with the other one. A 16-gon hole has the
  same shape.
- Two holes are nearly one size: their radii are 0.003 to 0.01 mm apart (each
  mesh up to 48 sides), or less than the depth of a side.
- A lower hole is a little wider than the own one (some hundredths of a mm), and
  its mesh is so coarse that its sides stand inside the own wall. Only the same
  mesh, side for side, is proven.
- A hole with draft has 16 or 18 sides, and each of its height bands leans less
  than 0.003 mm. The bands are then not joined to one cone.

With a record at the nominal radius:

- The model draws the thread: the roots are the wall on the declared radius,
  and the crests stand inside it.
- A counterbore is wider than the tap-drill hole and not wider than the thread.
- A counterbore is wider than the thread, and the floor of the record is at its
  step: no wall that the thread can meet stands in the span of the record.
- The tap goes on into a wider hole under its own that is not wider than the
  thread.

**Cost to change.** Two files in `camcraft-sim` and two calls in
`camcraft-app`. No file format changes.
