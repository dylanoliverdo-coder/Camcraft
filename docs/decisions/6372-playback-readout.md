## #6372 - Playback readout: program Z, work offset, deepest cut, fixture verdict

**Decided.**
- The playback place gets a second line: the tip Z, the work offset of the
  current operation, the deepest cutting Z of that operation, and the
  verdict of the Fixture check. A rapid adds `(rapid)` to the tip Z.
- The Z numbers are the Z the POSTED program reads, in the frame of the
  operation's own setup. The script holds world Z; the post subtracts the
  setup's WCS origin. One new function states that law for display
  readers: `camcraft_app::posting_program_z::program_z` (it calls
  `posting::wcs_context`, the post's own origin). A real post of the same
  operation pins it at two origins and a flipped X
  (`crates/app/tests/one_wcs.rs`).
- A frame the law does not carry (a flipped Z, which the post refuses, or a
  tilted or non-finite WCS) shows `not posted`, never a world number.
- The deepest cut is per operation (the lowest fed Z of that operation in
  the same `Script`), so it is in the same frame as the work offset beside
  it. The tip Z and the deepest cut read one script.
- The Fixture verdict is the Fixture row of the Checks tab, read as one
  stored word (`State::fixture_verdict`); the rows are not cloned each
  frame.
- Frame cost: the per-operation world depths are keyed on the `Script`
  itself. The work offset is read live for the current operation each frame
  (a few lookups, no `doc_version` key), so a work offset moved by any
  writer shows at once. The static part of the line is rebuilt only when
  its inputs change.
- `docs/ui/structure.md` says the playback card shows the readout line.

**Why.** The issue asks for a readout that explains what a verified pass
covered and says the deepest Z matches the posted program. World Z beside a
WCS name read as a program Z and was wrong by the origin.

**Dropped.**
- Per-body fixture coverage. The Checks rows hold the names of operations,
  not bodies. A per-body list needs a new check output; it is a follow-up.
- Arc sampling for the deepest Z. A vertical-plane arc is Z-monotone
  (`cl::plane`), so its endpoints give the range.
- One long line. It cut the readout at 1280x720, so the readout has its own
  second line and the whole text is its hover text.
- A program-wide deepest cut. Operations in different setups sit in
  different frames, so one number would have no WCS to name.

**Cost to change.** `crates/ui/src/sim_readout.rs`, the place in
`playback_card.rs` and `crates/app/src/posting_program_z.rs`.
