## #6575 - SolidCraft designs in units other than mm

**Decided.** The SolidCraft reader accepts the five design units of SolidCraft (mm, cm, m, in, ft). It reads the final body as stored, in millimetres. It refuses any other unit by name. The import note gives the design unit when it is not mm. The import does not change the project units.

**Where it is decided.** `crates/kernel/src/solidcraft/mod.rs` (`DESIGN_UNITS` and the check), `crates/geometry/src/solidcraft.rs` (the note).

**Why.** SolidCraft keeps body coordinates in millimetres for each design unit. Its `docs/native-brep.md` ("Units and numbers") says so, and the help of its `document.units` command says "values keep their meaning". Four designs made for the test with solidcraft-cli 0.50.0, one in each unit other than mm, hold the same 1 x 2 x 3 in box. Each one imports at 25.4 x 50.8 x 76.2 mm. The reader takes no other length from `document.json` or from the cache manifest. Only the body record has lengths.

**Dropped.**
- Accept each unit name. A new unit in a later SolidCraft would then pass with no check.
- Scale the body by the design unit. The body is in millimetres already, so a scale would make it wrong.
- Set the project units from the design unit (option B of question 3 in #6575). The note gives the unit, and the user decides.

**Cost to change.** One constant and one note. The four fixtures pin the reading for each unit.
