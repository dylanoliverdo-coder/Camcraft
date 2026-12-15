## #6594 - The B-rep face table in the project file (slice S1b)

Source: the plan of #6594, the maintainer's order on the issue that takes
the recommendations M1 to M7 with its conditions (a) to (d), and the owner's
decision O4. S1a (`6594-brep-faces.md`) recorded M1 to M7 for the import.
This file records what S1b does under each of them, the owner questions
that are still open, and the choices of this slice. This slice changes no
facet, stamp, toolpath or posted G-code.

### M1 to M7 in this slice

- **M1 (`tri_face` is a contract):** not touched. The stored ranges are the
  ranges that S1a built from `tri_face`; the load trusts them only when they
  tile the facets that load with them.
- **M2 (read-only `kernel::brep_view`):** not touched. The load reads no
  kernel code.
- **M3 (arc angles from the vertices):** not touched. An edge is stored as
  S1a read it, `Unread` included, and loads as it was stored (unit test
  `every_variant_the_key_writes_reads_back_equal` in
  `project/brep_faces_dto_tests.rs`).
- **M4 (store the table, optional field):** done here. See "The key" below.
- **M5 (which tolerance an edge carries):** not touched. The stored
  `tolerance` is the stated one, as in S1a. O4 (the measured gap) belongs
  to the slice that adds it.
- **M6 (sheets and partial meshes):** the body kind is stored and loads
  back (`solid`, `sheet`, `partial`; same unit test).
- **M7 (`forward`):** stored and loads back (same unit test).

### The key

- **Chosen:** the optional key `EntityDto.brep_faces`
  (`project/brep_faces_dto.rs`): serde default, not written when there is
  no table, read leniently, and no `PROJECT_VERSION` step. Condition (a)
  holds: `EntityDto` has no `deny_unknown_fields` (the same as
  `source_faces`), so an older build ignores the key and opens the file
  (pin `an_older_reader_ignores_the_key`). Only a table that
  `brep_faces::of` gives (one that stands for the facets now) is saved.
- **Why:** re-reading the STEP file at each open is slow, needs a new mesh,
  and depends on the pinned kernel version (M4).
- **Dropped:** a version step (it makes an older build refuse the file,
  which condition (a) does not allow).
- **Cost to change:** low. A later build can drop the key; older files then
  open without a table.

### The load check

- **Chosen:** a table lands only when all of these hold, in this order: the
  key reads; the ranges tile the facets and every id is inside the table
  (`BrepFaces::tiles`); every body span is inside the facets, faces and
  edges; the lists hold together (`BrepFaces::list_check`, see below); the
  table's chord is not coarser than its model's (see below); every vertex
  of a plane, cylinder or cone face is within the table's chord plus
  `VERTEX_SLACK_MM` of its surface (`BrepFaces::vertex_check`,
  `geometry/src/brep_faces_check.rs`). Else the model opens without the
  table, and the load gives one note:
  `model '<name>': its B-rep face table <why>; it is dropped, and the model
  opens without it` (pins `a_key_that_does_not_read_is_dropped_and_the_file_opens`,
  `a_table_that_does_not_tile_or_fit_the_facets_is_dropped_at_load`,
  `a_table_for_other_facets_is_dropped_at_load`).
- **Why:** the Prime Directive asks for a visible diagnostic. A load note
  reaches the user; a log line alone does not.
- **Dropped:** a log line only (the `source_faces` precedent); refusing the
  file (condition (a)).
- **Cost to change:** low.

### The vertex check refuses a broken frame

- **Chosen:** `vertex_check` now fails a plane, cylinder or cone whose
  direction is zero or not finite, and a chord that is not a finite length
  of zero or more. Before, such a face was skipped as if it were a spline
  (pins `vertex_check_refuses_a_degenerate_frame_instead_of_skipping_it`,
  `vertex_check_refuses_a_chord_that_is_not_a_length`).
- **Why:** a table read from a file must not pass the check by a broken
  frame. The import does not run the check. The `model_brep` readout of
  the plate still reads `ok` (test
  `the_interface_plate_tiles_its_facets_and_keeps_its_cylinders`), and so
  does the geometry test of `step::faces` that runs the check.
- **Dropped:** a second check only in the loader (two checks of one law).
- **Cost to change:** low.

### The chord of the check is held to the model's chord

- **Chosen:** the vertex check allows the chord that the table states, but
  the load first drops a table whose chord is coarser than the chord its
  model was meshed at: the model's recorded coarse chord
  (`model_fidelity::chord_of`), else the importer's chord cap
  (`geometry::import::step::CHORD_CAP`), plus 1e-9 mm of round-off. A model
  of unknown fidelity lands no table. Pins: the cases "a huge chord on a
  plane half a millimetre off" and "a chord coarser than the model was
  meshed at" in `a_table_that_does_not_tile_or_fit_the_facets_is_dropped_at_load`.
- **Why:** a file must not widen the check by a chord of its own. To raise
  the model's chord, a file must also mark the model as reduced fidelity
  (`model_fidelity`), which is then visible and which the fidelity law
  reads.
- **Dropped:** a limit from the bounding box (no source for a ratio); a
  fixed maximum (no source for a number).
- **Cost to change:** low.

### The lists of the table must hold together

- **Chosen:** `BrepFaces::list_check` (new, `brep_faces_check.rs`): each
  face's edges and each edge's faces rise (sorted, no repeats, as
  `faces_between` needs for `binary_search`); a face lists an edge exactly
  when the edge lists the face; each face is in its body's face span and
  each edge in its body's edge span; the body spans run in order without
  overlap; every surface, curve, end point and tolerance is finite; every
  direction is not zero; every cylinder and circle radius is above zero;
  and a cone's radius and angle are finite, with the angle less than a
  right angle (a cone of radius 0 at its origin is legal STEP, and the
  vertex check holds every cone face to its facets). Pins:
  `list_check_refuses_each_fault_by_name` (body facet, face and edge spans
  each have their own case) and the list cases of the load test above.
- **Why:** S3a will look up edges between faces. A list that is out of
  order gives a silent miss there, and a corrupt number gives a wrong ride.
- **Dropped:** checking this only in S3a (the table would be trusted at
  load and wrong later).
- **Cost to change:** low. The import builds lists that pass (the box and
  plate round-trip pins load their tables with no note).

### Left for S2 (before a slice reads `bodies` or trusts an imported table)

- **A facet range is not tied to the body of its face.** `tiles` and
  `list_check` accept a range whose face belongs to another body than the
  one whose facet span holds the range. No slice reads `bodies` yet. S2
  adds the check (`bodies[face.body].facets` holds the range) with a pin,
  before it reads `bodies`.
- **An edge that no face uses is not tied to a body edge span.** S2 adds
  this check with a pin, in the same change.
- **Only a loaded table runs `list_check`.** An imported table does not.
  The kernel sorts and dedups both lists, but it does not check that they
  agree both ways. S2 runs `list_check` on the import path too (in
  `step::faces::build` or `brep_faces::set`), so that one law holds on
  both paths.

### A `null` key is no key

- **Chosen:** `"brep_faces": null` opens like a file without the key: no
  table and no note (pin `a_null_key_opens_like_no_key`).
- **Why:** this build never writes `null`; a hand-edited `null` says "no
  table", not "a broken table".
- **Cost to change:** none.

### A model group row with the key is refused

- **Chosen:** the key is one of the model keys that a model group row must
  not carry, as `source_faces` is (`project/model_group_dto.rs`). Such a
  file is refused by the group's name (pin
  `a_model_group_row_with_the_key_is_refused_by_name`).
- **Why:** a group holds no facets, so a table on it is a corrupt row.
- **Cost to change:** low.

### A face id past `u32`

- **Chosen:** the ranges are read as `(usize, usize, u32)`; a face past
  `u32` does not read, and the table is dropped with the note.
- **Why:** no cast in the loader.
- **Cost to change:** none; the file form is the same JSON array.

### Open owner questions (taken without asking)

The owner has not answered these. Each takes the plan's recommended
option. None of them changes this slice.

- **O1:** a hole on a modelled thread takes the minor diameter, and the
  readout gives both values. Applies to S2.
- **O2:** a targeted stamp salt plus the table digest, not a version bump.
  Applies to S2, S3a and S3b.
- **O3:** the hole source stays out of `Hole`. Applies to S2.
- **O5:** a post header note on an exact ride. Applies to S3a.
- **O6:** sub-issues S1a to S4; #6550 closes with S2 and #6546 with S3a.
  This PR only refers to #6594; it opens no sub-issue.
