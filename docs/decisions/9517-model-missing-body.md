## #9517 - camcraft-sim check: a part of the generated machine model that has no body

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **A part with no body is NOT JUDGED.** The generated model makes no
  body for a part that states no size, and a note names the part. Before,
  the machine model check judged the bodies that were left and printed
  PASS: "the spindle side clears the work side". With no spindle or no
  table in the model, those words were not true.
- **One line for each part**, in part order, with the name of the machine
  file. A head: "part head has no spindle body: the spindle is not judged
  against the work side". Another part of the spindle side: "it is not
  judged against the work side". A part of the work side: "the spindle
  side is not judged against it". The note of the model says which number
  the file does not state.
- **No PASS when a part has no body.** The moves are still judged on the
  bodies that the model has, and a contact between two of them is a FAIL
  as before.
- **The tool envelope does not count.** It is the room of the largest
  tool, not steel, and the check does not judge it. A model without it can
  pass.
- **A URDF model does not change.** A link with no shape is usual in a
  URDF file (a frame), so the check cannot tell a missing body from a
  frame.
- **This changes the result for most shipped machine files.** For the slot
  program of the tests, 43 of the 75 files of `assets/machines/` had a PASS
  of this check. 37 of the 43 have one or more parts with no body, and
  they are NOT JUDGED now. The most frequent cause is a head that states
  no `body_diameter` and no `body_length`. A rotary part never has a body
  in the generated model: it states an angle and no length.
- **Not in this change:** the sizes of the shipped machine files. No size
  is guessed. A file gets its PASS again when it states the numbers, or a
  URDF model.
- **The rule is in `crates/simview` only.** `unmade` in `check/model.rs`
  reads the parts and the bodies of the model. A head is a part that
  states a spindle. `crates/sim` does not change.
