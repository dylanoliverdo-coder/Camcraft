# Multi-axis: tilted (3+2), rotary and 5-axis
**Paths:** `crates/motion/src/multiaxis/**`, `crates/motion/tests/multiaxis/**`, `crates/motion/tests/rotary_flow/**`,
`crates/app/src/operation/rotary_*.rs`, `crates/app/src/operation/kinds_rotary_*.rs`, `crates/app/src/operation/multiaxis_*.rs`,
`crates/app/src/operation/tilt*.rs`, `crates/app/src/operation/generate/rotary_*.rs`, `crates/app/src/rotary_*.rs`,
`crates/app/tests/rotary_*.rs`, `crates/post/src/kinematics/**`
**Overlap:** `kinematics` is also in the post card, so it gets the two cards. The rotary words of a post script are in the post card.
**Promise:** each pose keeps flute, shank and holder clear, also between two moves. Heights follow the tool axis of a tilted operation.
**Flow:** 3+2, planar kinds only (`params_tilt.rs`): planned in the tilted frame, then moved to the world. A 3D path has no 3+2 tilt.
5-axis: `multiaxis::stamp` puts poses on a finished path. Multi-Axis Contour (`curve.rs`) and Multi-Axis Deburr (`deburr_ride.rs`) make their own.
Rotary: `multiaxis::axis` fits the axis, `rotary_gate` selects the machine letter. Then `verify` (posed laws) -> saved path -> post -> A/B/C words.
**Who reads its result:** the post (letters, signs, rotary return), index swing checks (`posting_index_swing.rs`), first-traverse laws, playback, turning.
**Came back more than once:**
- The two ends of a move were proved, but not the poses between them: #6232, #6264, #1313. Ask: what proves the middle of the move?
- Edges, a strip or levels were skipped and the status was ok: #5636, #5942, #7372, #6168. Ask: does a note of lost coverage reach the status?
- A note of the base plan was lost on the 5-axis path (#6181), or it named wrong values (#6183). Ask: do all notes stand on the posed path?
- Heights were given or drawn in the wrong frame: #2416, #2991, #3148, #2389. Ask: is this number along the tool axis or along the setup Z?
- A law read a rotary line as if it goes through the WCS origin: #3127, #5455, #5223. Ask: is there a test with the pivot off the WCS origin?
- The posted A or B had the wrong sign or order: #4417, #4436, #4513. Ask: does a test turn the posted point back to the path point?
- The program left the rotary angle unknown, or left it tilted: #3300, #3466, #3540. Ask: which angle stands before the next section and at the end?
- The axis fit accepted a wrong axis: #208, #237, #71. Ask: what does the fit do with an off-center feature?
**Laws:** `base_notes`, `stamp_notes_tests`, `swarf_between_ends`, `swarf_rapids`, `posed_flat_gouge`, `rotary_verify`, `center_cut_multiaxis`,
`first_traverse_posed`, `upright_after_tilt`. The stamp rule of the 2D card is true here too.
