## #2903 - Four mesh laws of the removed truck STEP modules, pinned on the solidcore path

**Decided (unattended).**

- **A tie in the winding note is broken by the lowest face entity id.**
  `step_face_winding::winding_note` names the smaller side of each
  connected group as "wound against their neighbours". When the two sides
  are the same size, it used to name the side without the group's first
  shell member. That made the answer hang on the order of the members:
  box.step with #25, #32 and #39 turned named {#25, #32, #39} with #18 or
  #53 listed first, and {#18, #46, #53} with #25 or #39 listed first. It
  now names the side without the lowest entity id (compared as numbers).
  Why: the same file content gives the same answer in every member order.
  Dropped: the member position (order dependent), and a geometric vote
  by face normals (the check reads the p21 graph only, with no surfaces).
  Cost later: a tie is still a convention, so renumbering the file can
  name the other side. The "(k of n)" positions in the note still follow
  the member order, by design.
- **The crack pairs of a sheet are named in crack-point order.**
  `machining_mesh_open/inner_gap.rs` named the face pairs in the order of
  their sheet positions. On a sheet of three squares A, B and C with the
  cracks A|B and B|C, the shell order (#209, #109, #69) named B|C first.
  Each pair now keeps the least point of its crack (x, then y, then z),
  and the pairs are named in that order, with the position pair breaking
  a tie. The text still says "face k and face l" (positions), so a note
  with one pair does not change. Why: the first crack named is the same
  crack in every order. Dropped: naming by STEP entity id (the sheet
  record, `StepSheet`, has no face ids, and adding them changes the
  `sheet_mesh` API), and widest gap first (two equal cracks would tie on
  float noise).

**The four laws and their pins.** This section supersedes the #2903
cells of decision 917 ("Removed truck modules", gathered into
RECOMMENDED.md): rows `step_fit_tests.rs`, `step_nearest_tests.rs`,
`step_orient_tests.rs` and `step_seams_tests.rs`.

1. Unmeasured face (`step_fit_tests.rs`). Pinned before this PR at
   `crates/kernel/tests/machining_mesh_bounds.rs`
   (`a_face_with_no_surface_to_measure_is_refused_by_name`).
2. A boundary point on its own sheet (`step_nearest_tests.rs`). Truck's
   nearest-point search is gone, and no boundary point is searched now.
   A pcurve is written by the reader, or made by the kernel
   (`solidcore_trims`). Both are checked:
   - Kernel-made pcurves go through `solidcore_trims::checks::lifts_onto`,
     33 lift samples against the 3D edge. Pin:
     `solidcore_trims::checks::tests::a_made_pcurve_on_another_sheet_of_a_fold_is_refused_by_name`.
     It uses a degree 1 B-spline folded into three sheets. The edge's
     pcurve on its own sheet passes. On sheet 2 it is refused at 0.032 mm,
     and on sheet 3 at 0.048 mm.
   - Every record is checked by solidcore-ops `record_check::agreement`.
     At the pinned commit fa67b3f, the STEP reader runs it on every solid
     (solidcore-step `assembly.rs`, after `record_check::validate`). It
     lifts each pcurve at the start, middle and end of its edge interval,
     within the edge tolerance (`solidcore/src/eval/agreement.rs`,
     `Problem::Off`, "pcurve ... lifts off its edge's curve"). It takes
     three samples only.
   - Pins: `crates/kernel/tests/step_agreement/step_boundary_sheet.rs`.
     `every_boundary_use_of_a_read_flank_lifts_onto_its_own_edge` lifts
     every use of twisted_flank.step, spline_revolved.step and
     fillet_corner.step at 33 points. Each lies within its edge
     tolerance. `a_pcurve_moved_to_another_sheet_is_refused_by_the_record_check`
     moves one use of each curved face a quarter of the face's box, inside
     the box. The record check names that use, with `Problem::Off`.
3. Orientation in every order (`step_orient_tests.rs`). Pins:
   `crates/kernel/tests/step_agreement/step_face_order.rs`.
   - `the_winding_note_names_the_same_faces_in_every_order`: fails before
     the tie change above.
   - `an_outward_mesh_is_the_same_in_every_face_order`: the same outward,
     closed box at the same volume, in four member orders, with none, one
     or three faces turned.
   - `the_first_gap_named_is_the_same_in_every_order`: fails before the
     crack-point order above.
4. A seam bow against the gap tolerance (`step_seams_tests.rs`).
   - Within the tolerance: `crates/kernel/tests/step_edge_gap.rs`
     (`a_curved_edge_off_its_surface_meshes_at_the_loose_chord_on_one_finer_plan`,
     a rim 0.009 mm inside its wall that meshes within 0.02 mm), and the
     straight gaps `a_gap_just_under_twice_the_stated_tolerance_reads_with_a_note`
     and `a_file_without_a_stated_tolerance_keeps_the_fixed_cap`.
   - Past it, new: `a_curved_edge_bowed_past_twice_the_stated_tolerance_is_never_meshed`.
     The same rim is moved to 0.021 mm inside the wall. Observed: refused
     at the read, "first #15 at check: a vertex sits 2.100e-2 mm off its
     edges (limit 0.01 mm; the file states a tolerance of 0.01 mm)". The
     rim's vertex stays on the wall, so the bow puts it off its own edges.
     The straight gap past the cap is pinned by
     `a_gap_just_over_twice_the_stated_tolerance_is_refused_by_name`.
