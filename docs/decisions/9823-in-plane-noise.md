## #9823 - The limit of the YZ plane follows the three decimals of a program

**What was decided.**

- `midpose::IN_PLANE` is 8.7e-6, not 1e-6. That is the sine of 0.0005 degrees: the largest X of an axis that a program still writes with an `A` of 90.000. It is the rule that `HALF_TURN` has for the turn itself (#9729).
- The words "turns by 180 degrees or more" (`verify::turns_two_ways`) count a half turn in `B` only where `B` turns the axis by 5 degrees or more (`midpose::b_sweep`: `B` by |cos A|). At A 90 the `B` is rounding, and two poses on one wall can have B 0 and B 180. The law itself still reads the two ways there. No verdict changes by this point.
- The salt of #9729 has new bytes (`stamp_9729.rs`). A cache that `main` wrote between #9766 and this change can hold a turn between two Y walls with a clean verdict, so it reads `Stale` one time. The kinds are the same.
- The sentence of the Issues card says "on a half turn or more". It has 83 characters with the tool name of the tests, and the length test now reads it.
- The catalog example `multiaxis/five-axis` has new stamps.

**Why.**

- One step of a 32-bit number is 3.05e-5 mm at 300 mm from the origin. A wall of 20 mm then has an X of 1.5e-6 in its axis. Over the old limit, the turn was read as one way round, and 0 of 10 turns were named between two Y walls, against 10 of 10 between two X walls.

**Dropped.**

- A limit from the size of the model: the law reads the path and not the noise of its source, and the program has three decimals at each size.
- The angle between the two poses as the test for the words: under the axis, B -180 and B 180 are one pose, but a machine that gets the two numbers goes round. There the words are true.
- A second stamp module: it salts the same kinds, and two salts cost more than one.

**Cost to change.**

- Small: one limit, one predicate, the bytes of one salt and one sentence.
