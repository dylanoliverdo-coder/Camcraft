## #9467 - Report mouth diameter and computed depth in the `Spot depth:` note for `spot_to`

**What was decided:** When a Drill operation uses `CycleChoice::SpotTo` and stops above a hole floor, `spot_depth_note` keeps emitting a `Spot depth:` note that states the requested mouth diameter and the actual computed depth below the hole mouth (`c.entry_z - c.bottom_z`), formatted in the document unit, and omits the `set bottom_z to state the spot depth` advice. Plain `CycleChoice::Spot` (and `Auto` with a chamfer mill) keeps its existing note unchanged.

**Why:** Reporting the computed depth beside the requested mouth diameter lets the operator verify the cone-trigonometry result before posting and keeps the note consistent with the posted `Z` coordinate. Omitting the `bottom_z` advice avoids directing the user to a parameter that `spot_to_refusal` rejects.

**Considered and dropped:** Suppressing the `Spot depth:` note completely for `spot_to`. That would hide the computed plunge depth until the user inspects the posted G-code.

**Cost to change later:** Low. `spot_depth_note` in `crates/motion/src/drilling/spot_note.rs` owns the single `if let Some(mouth) = choice.spot_mouth()` branch; returning `None` there switches to omitting the note in one line.
