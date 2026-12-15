## #6233 - A chord end resting a rounding off another chord's interior is a touch

**What was decided.** The fix goes in the crossing law (`crates/sim/src/verify/crossing.rs`), not
in generation. The issue named both places and did not choose. A pair that `proper_cross_touch`
reads as a crossing is now read as a touch when one chord's end point lies within `CROSSING_TOUCH`
(1e-9 mm) of the other chord's interior AND the walk does not pass through there. The walk passes
through when the chord's other end and the walk's far point past that end stand on opposite sides
of the other chord, each farther than the touch. This is the test that `arc_wall.rs` `through()`
already makes for a vertex on a trace (#1659). The walk's far point is the far end of the joined
neighbour Feed chord (joint within the touch). Neighbours shorter than the touch are skipped, up to
8 of them.

The exact sign stays the law in every other case:
- the walk passes through (the #1134 pass-through probe still reports);
- the end has no joined walk past it (a rapid, the path's end, or a gap of even 2e-9 mm, so
  `a_joint_just_past_the_touch_keeps_the_exact_reading` holds);
- the other chord is shorter than the touch;
- the end is farther than 1e-9 mm from the other chord.

**Why.** A ring Bore ends each ring exactly on the keep-down link back to the centre. Turned by an
angle with no exact f64 sine (30, 45, -17.3 degrees), the ring's end lands a picometre off the
link's interior, and the exact sign reads a crossing. No snap like #5651's can carry these angles.
Before the fix, the pin at 30 degrees read `Crossing` on the Rough (moves 34, 35, 36 against 43,
and so on, ring by ring), and the unturned op read none. After the fix all three angles read the
same as no turn. Judging in the generation frame would need the frame threaded into verify for
every operation, which is a larger change. The law fix only ever removes a crossing where an end
lies within 1e-9 mm of the other chord and the walk turns back there or runs along it.

**What it accepts that the exact sign did not.** A walk that reaches a chord within 1e-9 mm, runs
along its line and leaves on the other side further on is not reported at that vertex. The exact
sign never reported that either when the vertex lay exactly on the line (collinear overlaps keep
the exact reading). So the law now reads the rounded case the way it reads the exact one.

**Pins.** `crates/sim/tests/gouge_laws/crossing_touch.rs`:
`an_end_resting_on_a_chord_a_picometre_off_is_a_touch`,
`an_end_a_picometre_through_with_no_walk_past_it_keeps_the_exact_reading`, plus the existing
#1134 probe. `crates/app/tests/wcs_rotation_carry/quarter_turn.rs`:
`ring_bores_verify_the_same_under_an_off_quarter_turned_wcs`.
