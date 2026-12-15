## #2520 - arc_chords: two radii that differ by float noise are one circle

**Decided.** `arc_chords` (`crates/cl/src/cl/moves.rs`) compares the two
endpoint radii with a tolerance, not with `ra != rb`. The new helper
`circle_radius_noise(ra, rb)` returns `Some(|rb - ra|)` when
`|rb - ra| <= 1e-10 * max(ra, rb)` (`ARC_RADIUS_NOISE`). For such an arc,
the chord step is the circle sagitta law at `tol - noise`, and the spiral
bound does not apply. All other arcs keep the spiral bound
`sqrt(8 * tol / hypot(r, 2 * |rb - ra| / d))` as before. An arc with
`ra == rb` gets the same chords as before (noise 0).

**Why the chords stay inside `tol`.** Let the two endpoint radii differ by
`noise`. Each chord endpoint is within `noise` of the circle of the curve
point that the chord spans, along the radius. The chord of that circle is
within `r(1 - cos(step / 2)) <= tol - noise` of the circle. Moving the two
chord endpoints by at most `noise` moves each point of the chord by at most
`noise`. So each chord is within `tol` of the curve. The unit test samples
the curve and checks this.

**Why `1e-10` relative.** A radius from `sqrt` or `hypot` of float
coordinates carries a few ulps, about `1e-15` relative. `1e-10` leaves a
margin of five orders over that. It stays below the half micron of the
lattice (`lattice`, 1e-6 mm) for radii up to 1 m. Thus a radius change of
one lattice step is a real ramp and keeps the spiral bound
(`a_lattice_step_of_radius_change_keeps_the_spiral_bound`). The scale is
relative to `r` because the float noise of a radius grows with `r`.

**The `tol - noise` step.** The noise is at most `1e-10 * r`. Against a
tolerance of 1e-3 mm, this changes `d / max_step` by a relative 1e-10 or
less. The lattice of 1e-6 on `d / max_step` absorbs that. If `noise >= tol`
(a tolerance below `1e-10 * r`), the arc keeps the spiral bound.

**`transform_rotary.rs` `chord_error_bound`.** It had the same exact compare
(`ra == rb`). It reports the error of the chords that `segments3` makes, so
it must use the same law. It now uses `circle_radius_noise` too: for a
noise-only arc it reports the circle sagitta plus the noise. Before, it
reported the spiral estimate, which is larger by about `tol / (12 r)`
relative: conservative, but it did not match the new chords. The unit test
`noise_radii_get_the_circle_bound_plus_the_noise` pins it. No golden reaches
this function (its only callers are in `transform_tests.rs`).

**Considered and dropped.**
- Keep the exact compare and record it: the chord count then depends on the
  last bits of the endpoints, and the issue asks to remove that.
- A continuous law (the circle law at an effective radius
  `hypot(r, 2 |dr| / d)` for every arc): the sagitta law does not satisfy
  the `|p''| * step^2 / 8` bound that proves the spiral case, and it changes
  the chords of each real spiral. That is more than this issue.
- An absolute threshold (for example 1e-9 mm): float noise scales with the
  radius, and an absolute value is either too small for large radii or too
  large for small ones.
- Absorb lattice-size differences (1e-6 mm) as noise: that is a real ramp
  at the resolution of the CL, not float noise. The spiral bound stays.

**Cost to change later.** One constant and one helper in `moves.rs`. A
change of the scale moves the chord count only of arcs whose radii differ
by less than the new scale. The pin tests name the edge cases.
