## #6534 - Whole-model 2D Contour depth ladder

**Decided.**

- Use the indexed section and overhead clearance from #6452. Keep the plane cache and
  budget in `contour_depth_planes.rs`. Unproven rings must clear both the section and
  the overhead shadow. `dense_filleted_overhang_ladder_is_fast_and_stops_at_overhang_floor`
  exercises this path.
- A whole-model ring that clears the part's XY hull still reads each tip and samples
  flank heights across each window, including its ends. The hull proof supplies
  clearance. The sample and unproven limit are set by `PROVEN_FLANK_READS` and
  `MAX_FLANK_PROBES`, and pinned by
  `flank_samples_cover_the_window_ends_and_unproven_rings_keep_the_lowest`.
- Use the shared `MAX_PLANE_WORK` budget for a whole-model generate. A tip or clearance
  read charges the full facet count. A proven flank read charges the fraction set by
  `READ_ONLY_DIVISOR`. A later full read of that plane reuses its cached section and
  charges only the difference. See
  `flank_to_tip_reuses_the_section_and_charges_only_the_full_allowance` and
  `the_radial_bands_of_a_finish_sequence_share_one_plane_budget`.
- Refuse with the reason when a visited plane exceeds the budget, cannot be sectioned,
  or cannot be read by the shadow index. Carry the error through tip, sampled flank
  and floor probes. The shadow failure and budget tests in `contour_depth_budget_tests.rs`
  pin these outcomes. A shadow that contains material can still stop the depth walk
  at its floor.

**Why.** The plate exposed repeated section and shadow work at dense vertex heights.
`whole_model_outside_ring_clear_of_a_dense_mesh_reads_a_bounded_number_of_planes` pins
the bound on fresh reads. The whole-model plate test also checks that the operation
finishes within its time bound and produces a feed move.

**Dropped.**

- A per-plane shadow union. The indexed reader validates the facet range and checks
  the shadow directly.
- A second section read when a sampled flank becomes a tip. The cache keeps the
  section and any refusal for that plane.
- Reading every flank height of a hull-clear ring. An unreadable flank outside the
  sample is unexercised. The whole-ring proof supplies clearance at those heights.
- A wall-clock cutoff or a budget reset between radial bands. The shared budget
  counts plane work across the whole-model generate.

**Cost to change.** The cap and charge weights are in `contour_depth_planes.rs`.
Changing the sampling or shadow reader requires rechecking the contour safety tests.
