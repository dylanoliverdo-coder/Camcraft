## #6545 - Name the setup of a carried gouge point, and keep the carried cell's range to the judged cut

**What was decided.** Three fixes from the outside review of merged #7578
(comment 7856226467, SHOULD-FIX 1-3) plus the root-case pin of NIT 7:

1. `stock_sim_carry.rs`: the `Entry::Carry` re-read branch hands
   `block_start..end` to `gouge_cell::keep` (was `block_start..planned.len()`).
   The cell carries only the judged range, so `carried_matches` can no longer map
   its point into every later setup's frame and name an operation that cut after
   the turn.
2. `stock_sim_carry.rs`: the `ops.start == block_start` guard in the
   `Entry::NewBlock` branch is deleted. `keep` stamps the range it is given onto
   the cell it stores, so the test was a no-op for the cell just kept, and acted
   on a cell an earlier step left behind: it widened `ops.end` across the new
   block's steps, naming operations a clean verdict had judged.
3. `posting_sim.rs`: the refusal text appends `" in setup <name>"` after the
   stated point when the point came from the reach (`reach.at` is `Some`) and the
   cell exists; the cell carries the frame of its own point. The left-wins reach
   reads the departed lattice, so without the mention the text stated a position
   in another setup's frame without naming that frame.
4. NIT 7: new pin `the_root_case_a_68_tap_drill_in_the_modelled_m8_thread_posts` -
   an M8 hole as a 40-gon of the minor radius 3.4 (chord Ø6.779, the issue's
   number) with the Ø6.8 tap drill posts with no problem, the report is clean
   and the modelled through bore is found at the chord band.

**Why.** The issue's P2 is a user who cannot find the cause of a refusal: the
text stated a point in a departed frame, and a carried cell could convict
operations that cut nothing. The root case (Ø6.8 tap drill in the modelled M8
thread, minor Ø6.779) had no program-level pin; its only evidence was the MCP
probe in the issue body.

**What was considered and dropped.**
- The review's alternative for item 2 ("compare against the block that produced
  the cell"): `keep` already sets the exact range, so deletion is the same change
  with less code.
- Mentioning the setup only when its frame differs from the final frame:
  `judge_clause` cannot cheaply know the final frame, and `cell.frame` is always
  the frame of the cell's own point, so the one simple always-true rule is to
  state it whenever the cell exists and the point came from the reach.
  Single-setup worlds carry no cell and get no mention.
- The side-on pin `the_side_on_carry_names_nothing_cut_after_the_turn` is a
  regression guard, not a red-before pin: `FaceEnd` faces the model top and may
  not reach the mapped gouge point either way, so it can pass before the fix.
  It pins the narrow range for later changes.
- NIT 8 (split), NIT 4/5/6: out of scope for this issue.
- The root-case pin's credit-note assertion (a `not_judged` note naming
  "through hole Ø6.80 mm"): dropped after the diagnostic run of 2026-12-28.
  The verdict charges no column in this case's chord band (gouge_cells 0,
  max_gouge 0), and `credit_through_bores` returns nothing when
  `gouge_cells == 0`, so no note can exist for it. The pin was re-scoped to
  the issue's Done means instead: no problem, clean report, bore found. The
  lattice numbers were verified correct - the detected bore centre matches
  `m8_band_centre` to 1e-6 - and forcing a charge would need an oversize
  drill, which is the departed-stock credit scenario the earlier pins in
  this file already cover.

**Cost of changing later.** Item 3 is text only: reverting it restores the old
format, and only `MAIN_GOUGE` in `named_setups.rs` pins the exact text. Items 1
and 2 change which operations a refusal can name; widening the range again
revives the misnaming this issue reported.