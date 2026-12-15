## #6594 - The B-rep face table of a STEP import (slice S1a)

Source: the plan of #6594 and the maintainer's order that takes the
recommendations M1 to M7 (recorded on the issue). This slice carries the
face data into the app and changes no output: the mesher, the facets, the
stamps and the posted G-code stay as they were.

### M1 - `tri_face` is a contract

- **Chosen:** one entry per welded triangle, an index into the same body's
  `record.faces`; a triangle leaves the mesh only together with its entry
  (the weld); `turn_outward` changes the winding only. A doc line on
  `MachiningMesh::tri_face` says so, and a kernel test pins it
  (`tri_face_is_one_record_face_per_triangle_and_covers_every_face`).
- **Why:** every later slice (holes, edge rides, deburr) depends on it. It
  already holds; the pin makes a change visible.
- **Dropped:** a change in the mesher to carry the face in a second way.
  The maintainer ruled the mesher out of scope.

### M2 - a read-only `kernel::brep_view`

- **Chosen:** `FaceKind`, `face_kind` and `faces_of` moved out of
  `thread_detect` (which re-exports them) into `brep_view`. New there:
  `edge_kind`, `edges_of` and `record_view`. The module only reads the
  record; it never changes, meshes or loads one.
- **Why:** the thread detector and the face table read the same record, so
  one adapter keeps the two readings equal.
- **Dropped:** a second adapter in `geometry` (it would need the record
  type, so a new dependency), and a copy of the detector's code.

### M3 - `Edge.nurbs`, arc angles from the vertices

- **Chosen:** a circle's start angle and sweep come from the angles of the
  two edge vertices about the circle's frame. The edge's `interval` is
  cross-checked against them only when the edge has no NURBS form (with one,
  the interval is in the NURBS parameter). A vertex that is off the curve by
  more than the edge's and the vertices' tolerances, or an interval that
  disagrees, gives `Unread`, which no later slice may use as exact.
- **Why:** it needs no assumption about which STEP edges carry a NURBS
  form, and a wrong reading becomes a refusal, not a wrong ride.
- **Dropped:** trusting `interval` alone; evaluating the NURBS form (more
  code and no gain for a line or a circle).

### M4 - store the table, as an optional project field (S1b)

- **Chosen:** the table is stored with the project as an optional field that
  an older build ignores, and checked at load (it must tile the facets, and
  every vertex must lie on its face within chord + 1 um). S1a keeps it in
  memory and in the world only and adds no project key. Condition (a) of the
  order holds: if the key would make an older build refuse a file, S1b stops
  and the maintainer is told.
- **Why:** re-reading the STEP file at each open is slow (seconds), needs a
  new mesh, and depends on the pinned kernel version.
- **Dropped:** re-reading as the main path. It stays an optional repair on a
  byte-identical file.

### M5 - which tolerance an edge carries

- **Chosen:** S1a stores `Edge.tolerance` as the file states it, and says so
  in the field's doc. `model_brep` reports its range on the plate. A measured
  gap per edge (from `step_edge_gap`) is added only if the readout shows that
  the stated value is too small for the 0.01 mm ride budget.
- **Why:** the stated value needs no new measurement and is already in the
  record. The slice that needs the budget (S3a) can then decide with data.
- **Dropped:** a new measurement pass in this slice (it would touch the
  import path that must not change).

### M6 - sheets and partial meshes are included

- **Chosen:** each body of the file has a `BodySpan` with a kind: `Solid`,
  `Sheet` or `Partial` (a solid whose mesh leaves faces out). A body whose
  record and mesh do not fit drops the whole table with a note and the
  import goes on without it.
- **Why:** the table must tile all facets of the mesh, so a file with a
  sheet needs its faces too; the kind lets later slices refuse them by name.
- **Dropped:** tables for solids only (a file with one sheet would have no
  table at all).

### M7 - `OrientedFace.forward` is carried

- **Chosen:** `BrepFace.forward` takes the flag of the first shell that
  lists the face; a face that no shell lists reads `true`.
- **Why:** the exact normal of a face is its natural normal or the reverse;
  later slices need it to tell material from air.
- **Dropped:** one flag for each shell (a face is in one shell in a valid
  closed solid).

### Choices of this slice outside M1 to M7

- **No error from the build.** `faces::build` runs at the end of the import,
  on the final meshes, so a budget retry or an edge-gap loosening never
  leaves a table of an earlier pass. Any mismatch drops the table with the
  note `STEP: the B-rep face table was dropped (reason)`. The import is
  never refused for it.
- **`FaceRanges` is a module of slice functions** (`geometry::face_ranges`)
  that `source_faces` and `brep_faces` share, not a struct. `SourceFaces`
  keeps its public fields and methods and calls the shared functions.
- **Not in S1a:** `BrepFaces::moved` and `digest` (the pose and the stamp
  salt belong to S2 and S3a, which need them) and the project key (S1b).
- **`step.rs` split:** the syntax locator (`locate`, `scan`) moved to
  `step/locate.rs` unchanged, to keep `step.rs` under the 400-line law.
