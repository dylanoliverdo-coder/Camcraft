## #8584 - Skip short open waterline ring runs that exceed the ramp lap cap

**What was decided:** Moved `PlanError::RunTooShort` vs `PlanError::Refused(String)` into `crates/motion/src/finishing3d/rings_ramp.rs` and wired it through `rings_ramp_along.rs` (keeping #8583's `cut_above` start and fitted-arc ramp logic intact). When an **open** run (after splitting/trimming) is too short for a certified ramp entry within `MAX_RAMP_LAPS`, `rings.rs` skips that run (emitting no unproved plunge), records `(z_tip, poly)` in `SkippedRuns`, and logs a `note_lost` summary naming the level and ramp angle (without starting with `"ramp entry at z ... refused: "`).
- **Skipped-stock plunge guard:** Any later straight plunge below a skipped level (`z_tip < skip_z - 1e-6`) within `2r + tol` in XY of a skipped run is refused by name (`"ramp entry at z ... refused: straight plunge at z ... crosses stock left by skipped short open run"`). This covers later waterline ring plunges (`!ramped`), certified `RampEntry::Normal` vertical plunges at `cs` (tip `cs.z - r`), and Morph's loft pass (which refuses by name if any ring run was skipped before emitting loft runs).
- When **no** move is emitted at all and runs were skipped (`!any && skipped_short > 0` with no non-rapid moves), `finish_ring_notes` returns `GenError::Invalid` naming the lap cap, ramp angle (formatted without rounding nonzero angles to `0.0`), and lower clearance plane instead of `"no surface reaches within one ball radius"`. Closed rings and all safety refusals (overhangs, open edges, wall bites, zero ramp angle) keep `PlanError::Refused`.

**Why:** Even after #8583 starts ring ramps from the cut above, short open runs still hit `need / total > MAX_RAMP_LAPS` (e.g. 20x20x10 block with 0.1 deg draft at 1 deg ramp refuses at z 5.5909; 0.05 deg draft at 3 deg ramp refuses at z 2.6515; 0.2 deg draft at 15 deg ramp refuses at z 6.5707 on `upstream/main` `e0eea9f327`; `rings*.rs` unchanged through `06c8cf5724`), aborting the whole finish via `guard_shaped`.

**Considered and dropped:**
- Raising `MAX_RAMP_LAPS`: only delays the failure and creates huge move counts (#8583).
- Ignoring lap-cap notes in `guard_shaped`: could hide a refused closed ring or trigger an unproved straight-plunge fallback.

**Cost to change:** Low; `finish_ring_notes` and `PlanError` stay isolated in `rings_ramp.rs`, keeping `rings.rs` and `rings_ramp_along.rs` within 400 lines.
