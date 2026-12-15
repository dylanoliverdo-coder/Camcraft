## #6544 - Klartext post: a turned or flipped setup posts as an upright one, with a clamp note

**Decided.** The Klartext post (`assets/posts/heidenhain-klartext.cps`)
accepts the stream's `PartTurn` and `PartShift` instead of refusing them as
unknown parameters. It reads them only to check them: `PartTurn` must be nine
finite numbers that make a rotation (orthonormal rows, determinant +1, within
1e-6), `PartShift` three finite numbers, and a setup must state both or
neither. Then it writes the same words as for an upright part, plus one
comment before the operator's checks: `PART TURNED IN THIS SETUP - CLAMP IT
AS THE SETUP STATES`. The turn joins the setup signature, so one program
still holds one setup: a turned and an upright setup in one program refuse as
before. The preset is the setup's own, through cycle 247 `Q339`.
`turnNumbers`, `turnIsRotation` and `writeSetup` define these checks.
The tests in `crates/post/tests/klartext/turned_setup_tests.rs` pin the
refusals, the preset and the clamp note.

**Why.** The stream's X, Y and Z are already in the turned frame (the Haas
trunnion post relies on the same fact and finds its A and B from the turn).
The Picomax has a fixed table, so the operator clamps the part in its turned
position. The clamp note tells the operator how to set up the part. The post
refuses unreadable or invalid turn metadata because it cannot confirm the
setup described by the stream.

**Review refresh.** The app fixture uses `floor_stock: 0.0`, matching the
facing fixture in `crates/app/tests/klartext_builtin.rs`. This preserves the
fixture's cut depth. The turned golden is generated from the merged post so
the pin compares current output.

**Dropped.**
- Baking the turn into X, Y, Z in the post: the points are already turned,
  so a second turn would cut in the wrong place.
- A `PLANE SPATIAL` or `CYCL DEF 19` tilt: the machine is 3-axis and the
  setup turn is a clamping, not a tilt of the working plane.
- Refusing with a hint: the issue asks that the job posts.
- Also reading `WcsYaw` or `WcsFlip` here: other parameters, other issue.

**Cost to change.** Low. One post script and its tests. If a later machine
indexes a table to the turn, it reads the same two parameters, as the Haas
post does.
