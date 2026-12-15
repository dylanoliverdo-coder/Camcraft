## #6305 - Axis4 deburr keeps the tangent rotary-plane pose on every libm

**What was decided.** The Axis4 pose search (`Lean::candidates` in
`crates/motion/src/multiaxis/deburr_pose.rs`) solves
`r cos(l - phi) = -k` for the lean `l` that keeps the tool axis square to
the rotary axis. When the root `q = -k / r` is `+-1` the pose is a
tangent root: a level 90-deg edge whose across direction lies in the
rotary plane (the side walls of the #5636 window mouth with an A axis
about X), under a 90-deg cone, has exactly one rotary-plane pose, the
upright axis. There `q = sin(h) n.x / (cos(h) |c.x|)` with `h = 45 deg`,
and its last bit is rounding. Measured on the mouth's walls: `n.x` is
`0x3fe6a09e667f3bcd`, `|c.x|` one ulp less. macOS (and, by the green
Linux gate, glibc) round `sin(h)` one ulp under `cos(h)`, so `q` is
exactly 1; the MSVC runtime rounds `sin(h)` equal to `cos(h)`, so `q`
was `1.0000000000000002`, and the strict `q.abs() > 1.0` dropped the
upright pose: 14 segments had no pose, their neighbours were blocked,
and 22 of 93 mm of the mouth broke. A root up
to `TANGENT = 1e-12` past 1 is now taken as the tangent pose and `q` is
clamped to `[-1, 1]`.

**Why.** The pose is real: the test of #5636 asserts the upright axis on
those walls and Linux cuts it. Rounding must not decide whether a legal
pose exists. The clamp leaves the axis at most `r * 1e-12` rad off the
rotary plane, far below the `1e-9` that the Axis4 tests hold and far
below any real miss (a 1-deg miss gives `|q|` near 1.035 and stays
refused; pinned as the control case).

**Considered and dropped.**
- Loosening the window-mouth test: it would hide a real lost cut.
- A platform-independent sin/cos (for example a bundled libm): a new
  dependency for one comparison, and other tangent roots would stay
  fragile to the input geometry's own rounding.
- Special-casing `h = 45 deg`: other cone angles meet tangents on other
  wedge angles; a tolerance covers them all.

**Cost to change later.** One constant and one clamp; the pin
`axis4_keeps_the_tangent_upright_pose_whatever_the_last_bit_of_the_half_angle`
sweeps the half-angle 4 ulps each way and fails on every platform if the
tolerance goes.
