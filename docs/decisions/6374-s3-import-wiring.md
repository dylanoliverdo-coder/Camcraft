## #6374 - Import wiring, the record of found threads, `list_threads` (slice S3)

**What was decided.** A STEP import scans its final meshes once for modeled
internal threads and keeps the finds as a record on the model. The record
changes no facet and no toolpath. `list_threads` (read-only MCP) and a count
in the `import_model` answer show it. No version step of the project file.

1. **A plain scan type in `geometry`.** `thread_scan::{ThreadScan,
   FoundThread, ScanState}` hold plain numbers and texts. The kernel types
   exist on native builds only, and `StepMesh` exists in the browser build too,
   so the field cannot hold them. The detector's output is mapped in
   `geometry/src/step/threads.rs`.
2. **The scan runs once, after the budget retry loop.** `read` hands the final
   `meshes` to `threads::attach` as it returns. The facet index of a solid
   starts where the facets of the solids before it end, the order in which
   `finish` pushes them. Pins: `a_file_that_needs_a_budget_retry_gives_finds_for_the_final_mesh`
   and `a_file_with_two_solids_gives_each_find_the_facet_offset_of_its_solid`
   (each facet of each range lies in the crest-root band and the extent of its
   own find; the pin moves the second solid in X, so a missing
   offset puts the ranges on the wrong solid).
3. **An unfinished scan reports what it could not check.** A sheet,
   an open mesh, a mesh the detector refuses, exceeding the face budget or
   cancelling the scan gives `NotChecked(reason)`. The import keeps earlier
   finds and adds one note. The individual scan failures have these pins.
   `a_cancelled_scan_says_so_and_never_reads_as_no_threads`,
   `an_open_mesh_is_not_checked_and_earlier_finds_are_kept`,
   `a_scan_over_the_face_budget_is_not_checked`,
   `a_mesh_that_the_detector_refuses_is_named_and_never_refuses_the_import`,
   and `a_sheet_is_not_checked_and_the_import_says_so_once`.
   A file with several solids and one unscanned part reports `NotChecked`.
4. **Class B1 and B2 (plan 6.5).** `classify` gives the class B2 reason (no
   bore can be built: cut by another feature, end not buildable, profile not
   measured, cone entry and blind thread "not built yet") and the class B1
   list (tapered, flank angle, multi-start, partial, pitch not constant). The
   words equal the refusals of `thread_plug::from_find`; the test
   `each_cause_reads_as_the_plug_reads_it` and the two after it compare them
   for each cause and each end kind. A B2 reason beats a B1 one. The public
   plate model reads as two M8x1.25 finds, class B2 "cut by another feature",
   as the plan said it would (`the_plate_gives_two_m8x1_25_finds_cut_by_a_counterbore`).
   The same pin checks that the detector reads the counterbore end of each
   plate thread as a general face and reports `through: false`.
5. **The match to the tables is not saved.** `ModeledThread::new` makes the
   fit, the label and the cause from the measurement with `thread_table::fit`.
   A record read from a file is matched again, so a table fix reaches saved
   projects and the file holds no spec to keep in step.
6. **The stamp records the mesh revision and the facet count.** The
   `brep_faces` and `source_faces` records use the same pattern. After a facet
   edit keeps a record, `list_threads` reports false for `ranges_valid` and
   `replaceable`. It reports "model changed since detection" when the find
   has no class B2 reason. The pin is
   `list_threads_says_a_thread_is_replaceable_only_while_its_ranges_are_true`.
   A re-import sets or clears the record through `with_threads`.
   `keeping_fidelity()` keeps it stale during a repair, as plan 5.4 says.
   A copy of a stale record stays stale. Undo restores the previous record.
7. **The project file keeps it** under `modeled_threads` (rev, len, the
   measurement of each find, the facet ranges, the unit that was assumed for a
   file with no unit, and the reason when not checked). The key is lenient and
   has no version step (plan 5.5). In a current reader, a STEP model without
   a usable record reads as "threads not checked". The loader drops a malformed
   record and logs a note. It checks numeric fields, the axis magnitude,
   handedness, text and list lengths, facet ranges and field names. A record
   must be an object with a list of finds. The extent must produce a finite
   depth, and facet ranges must be ordered and disjoint. The pins are
   `the_record_rides_the_project_file_stale_or_not_and_keeps_the_assumed_unit`
   and `a_record_that_is_not_valid_is_dropped_at_load_and_the_model_reads_as_not_checked`.
8. **`list_threads`** is on the read-only list. It answers `checked`:
   `complete`, `not_checked` (a scan that did not finish, or STEP text with no
   record) or `not_applicable` (no STEP text). It lists the finds and no
   callouts: the callout record is slice S6a. `import_model` answers
   `modeled_threads` (a count) and, when the scan did not finish,
   `threads_not_checked`. The scripting `cam.import` result is not changed.
9. **Separate STEP import records.** The thread scan and the B-rep face
   table from #6639 travel as separate optional fields. The merge keeps both
   fields in the import result and both writes in the landing and undo commands.
   The STEP mesh is shared, so the two records can use the facet indices of the
   same final mesh. The tools remain separate because either record can be absent.

10. **The hand and the names are pinned.** `found` maps the hand of the helix
    and the end and cause names to the record. `the_hand_of_the_helix_reaches_the_record`
    and `each_end_and_cause_has_its_own_name_in_the_record` call it with a
    left-hand helix, with each end kind and with each cause. A flipped hand
    arm or two swapped names turn them red.
11. **A sheet gives a note on each import.** A file with a sheet reads
    `NotChecked` and the import adds one note, also for a file with no solid.
    The option to drop the note for a sheet-only file was not taken: a note
    that is too much costs one line, and a silent skip could read as "no
    threads". The scan state is the same in both cases.

**Why.** The plan (6.1, 5.2, 5.5, 6.7) wants the scan once on the final mesh,
the finds as a record, the guard to read zones whatever the facets are, and a
scan that did not run to be named. This slice only records; S4 reads the zones.

**Dropped.** Kernel types in `StepMesh` (not in the browser build). A second
read of the file for the scan (a second kernel run on every import). Saving
the matched spec (it would need a name lookup and would go stale with the
tables). A version step for the key (plan 5.5: lenient). A `scan: bool` switch
for the "bit-identical with and without detection" pin: the pin compares the
facets with the kernel's own meshes (`the_facets_are_the_kernels_own_with_the_scan_or_without_it`);
the scan takes shared references only. Combining thread and B-rep metadata in
one optional field would tie their availability together.

**Cost to change.** The match windows are `thread_table_fit.rs` constants (S1).
The class texts are one function (`classify`) and its tests. The key can be
widened later because an unknown key reads as a dropped record, never a refusal.

**Not exercised here.** This slice exposes the record through MCP. The UI
record display belongs to S9. S4 and S8 cover its use in toolpath safety and
hole recognition. The record's UI and scripting re-import and fixture landing
paths have no direct pin. A unit test opens the second of two meshes by hand
to exercise the open-mesh scan and confirm that the first mesh's finds stay.
