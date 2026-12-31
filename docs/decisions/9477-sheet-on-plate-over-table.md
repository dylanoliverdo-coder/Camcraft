## #9477 - The count of closed bodies at a place shows a sheet on a plate over a table

**Decided.** The second rule of #9433 (count the facets on one line) is replaced.
`pick/winding/sheet.rs` now asks how many closed bodies can hold a place directly
beside the facet, and it reads that from up to 15 ways to the outside.

- Outside, the count is 0. At each wall that a way passes, a body starts or ends for
  each facet there. So `k` bodies and a wall with `m` facets give `|k - m|`, and each
  second number from there to `k + m`.
- All ways from one place must have a count in common. The counts on the two sides of
  the facet must fit the facets between them. If not, no set of closed bodies gives
  this mesh, and the mesh is open.

**Why.** With a table below the plate, one line has 3 facets at the sheet and 3
elsewhere. Closed bodies that overlap can give that line, so no rule on one line
can hold this mesh. The way to the side shows it: the plate has one wall there, so one
body holds the plate, and the sheet above it needs three.
The side walls of the sheet show it too: the closed block beside such a wall holds one
body, no body is in the gap, and three facets are between the two.

**The place.** A place that is free on its two sides is given first, because it is
under the gap. If there is none, it is the first place with no count.

The new rule also gives each answer of the old one: a line with more facets at one
place than elsewhere has no count that fits. So the old rule is removed, not kept
beside the new one. The free ways of #9414 and of rule 1 of #9433 are the case "no
body on the two sides".

**A doubt says nothing.** A way that passes within the tolerance of an edge is not
read. When two ways give an odd and an even count, one of them missed a facet, and
the place is not judged. Facets at one place that are not parallel are counted one by
one: that permits more counts, never fewer.

**At one place** means not more than the tolerance (0.001 mm) apart, also for the facets
at the start. Those can be from 0.001 mm before the place to 0.001 mm behind it, so a
plate of 0.0015 mm about the wall of a block has its two walls there. They are counted
as two walls. The place beside the facet is behind the last facet of the start. If the
next facet leaves less than 0.0005 mm of room there, the place is not judged. (Found by
the pre-read of PR #9529: two closed meshes read as open.)

**Considered and dropped.**

- Read each body that shares no edge with the sheet alone, and leave it out of the
  count. A plate of two layers with the size of the sheet shares its edges with the
  sheet, so that job would still post.
- Count the facets above and below the sheet each by itself (the start that the
  issue names). A body that starts at the sheet and ends in the table gives the same
  counts.
- Read the direction of the facets. The check does not read it on purpose: the
  simulation does not read it, and a facet that faces the wrong way is no gap.

**Where the code is.** The count along one way (`Held`, `held_along`) and the helpers
that it needs are in `camcraft_geometry::geometry::closed_count`: they read triangles,
points, counts and a tolerance only. `pick/winding/sheet.rs` in app has the places and
the ways to ask. It finds the facets near a way with `ray_index`, which stays in app,
and passes them in. So `camcraft-geometry` needs no index, and there is no new
dependency between crates.

**Time.** It is not the same for each stock. The three meshes that were read first
took about as long as with the old rule (release build, the same Mac): 9.4 s and 7.6 s
before for `qa-q01-plate.obj` two times, 6.0 s and 6.1 s for `hole-work.obj` two times,
8.5 s and 7.8 s for a ball of 155 680 facets. Review 1 of PR #9529 read more meshes
(release build, one thread, a host with much other load, so read the ratio):

| Stock | Facets | Old rule | New rule |
|---|---|---|---|
| closed, two grids in contact | 38 400 | 1.9 s | 2.4 s |
| closed, two grids in contact | 504 600 | 20.0 s | 23.8 s |
| closed, two grids in contact | 998 784 | 34.3 s | 41.0 s |
| closed, the same mesh two times | 504 600 | 92.6 s | 95.4 s |
| closed, five blocks on a plate of 600 mm | 72 | 1.44 s | 2.87 s |
| open, large facets | 1 968 | 10.95 s | 78.0 s |
| open, large facets, found by the new rule only | 2 128 | 124 s | 179 s |

So a closed stock takes up to about 2 times as long, and an open one up to about 7
times: the scan does not stop at the first sheet, because it looks for a place that is
free on its two sides. The answer is kept for each mesh content.

**Known limits.**

- If each way to the side is in doubt, or passes more bodies, the counts can have a
  number in common, and the sheet is missed. Such a mesh reads as closed, as before.
  A sheet on a plate of two layers, with one more plate 2 mm over the whole gap, was
  missed in 11 of 12 poses. A job with a Face through that upper plate does not
  post: the Face refuses the mesh by name. No job that posts was found.
- The limits of #9433 for the distance of the places, for a body that is not thicker
  than 0.001 mm, and for the time stay.
- The rows are synthetic. No mesh of a real exporter was read.

**Cost to change later.** Small: one function behind `open_at`.
