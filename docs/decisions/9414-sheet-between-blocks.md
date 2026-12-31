## #9414 - A sheet between closed blocks is an open mesh

**Decided.** `pick::winding::open_at` has one more test. When no edge shows a gap,
and an edge has more than two facets, each facet of the mesh is asked: is there a
free straight way to the outside from each of its two sides? If yes, the
facet is a sheet with no solid behind it, and the mesh is open
(`pick/winding/sheet.rs`). The ways are the normal of the facet, the six axes and
four flat ways.

**Why.** A block without a top, with two sides, has two facets on each edge of
the gap. A closed block against that edge adds two more. The count is even, and
the facets are on different sides, so the edge is the same as at a wall that is there
three times. Only the floor of the sheet shows the difference: it is free from
below, and it is free from above through the gap.

**Why it does not hold a closed mesh.** A facet of a closed body has the solid on
one side. Each way from that side crosses the body. Each doubt counts as a
crossing: a way that passes a facet within 0.001 mm, and a facet that is parallel
to the way. A test with 400 heaps of closed blocks, each also turned and with the
corners of an STL, finds no sheet.

**Considered and dropped.**

- To read each connected body alone (the idea of the issue). The walls of the
  sheet lie on the walls of its neighbours, so nothing says which facet is of which
  body. With other diagonals the facets are not equal either.
- To join the sides of the facets about each edge, and to look for a facet with one
  space on its two sides. It is exact for a mesh whose facets share whole edges.
  Two closed blocks that share a part of a face do not, and it called them open.
- To ask only the facets on an edge with more than two facets. Where closed
  blocks cover the rim, and the two sides have different facets, only the middle
  of the floor is free, and it touches no such edge (found by a pre-read of the PR).
- To cast ways for each facet of each mesh. A mesh with two facets on each edge
  has its answer from the edges, so it pays nothing.

**Time.** A mesh with two facets on each edge pays nothing. If one edge has more,
each facet of the mesh is asked. The worst case is a closed mesh that is there
two times. In a debug build on a busy host, a ball of
79 600 facets takes 0.5 s, and the same ball with two sides (159 200 facets) takes
20 s. The answer is kept for each mesh content.

**Known limits.**

- A sheet with a closed block on each of its outer sides, also below, read as
  closed here. #9433 holds it (`9433-sheet-over-a-body.md`).
- A block without a top, with two sides, and a closed block of the same outline on
  it reads as closed. Its facets are those of a tall block with a low block in it,
  and these two are closed (a row of `open_edge_tests`).
- A sheet that no straight way of the list leaves on the two sides (it stands under a
  roof, or in a bent hole) reads as closed.
- The place in the line is on the sheet under the gap, not on the edge of the gap.
- The limits of #9328 for a curved sheet and for needles stay.

**Cost to change later.** Small: one function behind `open_at`.
