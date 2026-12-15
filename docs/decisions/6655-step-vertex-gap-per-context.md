## #6655 - Each STEP solid keeps the vertex gap limit of its own context

**Decided.** The vertex gap limit of an imported STEP solid (#5119,
`VertexGapLimit`) now starts from the distance uncertainty that the solid's
own representation contexts state: the contexts of every representation
that lists the item, and the least of them when there is more than one
(`LengthUnits::contexts`, `crates/kernel/src/step_length_units.rs`). A
solid that is also listed in a looser context keeps the finer limit. When
none of its contexts states an uncertainty, or no representation gives the
item a context, the limit starts from the least uncertainty that any
context of the file states, as before. The bounds do not change: never
under 0.001 mm (`HEAL_GAP_LIMIT`), never over 0.01 mm
(`VERTEX_GAP_CAP_MM`). The rule is `VertexGapLimit::for_item` in
`crates/kernel/src/step_vertex_gap.rs`; the read loop of
`crates/kernel/src/solidcore_step.rs` calls it for each solid.

The length unit keeps its own rule and map (`context_of`, the first
representation by entity id). The limit reads a separate map of every
context (`contexts_of`), so the unit behaviour does not change.

**Why.** The reporter's file could not be attached, so the cause is read
from the refusal and from the public SolidCraft STEP writer. SolidCraft
writes the loosest accuracy of its bodies in the file's context, and gives
each body whose accuracy is finer a context of its own that states it
("a reader takes each body as good as it is and not as good as the loosest
body beside it"). A body's accuracy there is the loosest tolerance of its
record, edges and vertices, so a body with a vertex 0.0022 mm off its edges
sits in a context that states at least that. CamCraft took the least
uncertainty of all contexts for every solid: 1e-5 mm, the fine bodies'.
That held the loose bodies to 0.001 mm and refused them: "5 of 17 solid
item(s) refused ... the file states a tolerance of 1e-5 mm". The 12 fine
bodies imported. With this rule each body is held to what the file states
for it. The least was chosen for the edge gap cap because "a face's own
context is not known where the cap is used"; at the vertex check the item
is known.

Scope of the evidence. SolidCraft writes contexts for each body from
commit 3126b7a132 (#18354, 2026-11-18). Before that commit it wrote one
context that stated the loosest accuracy, and that file would not be refused
this way. The issue's message (1e-5 mm stated, 5 of 17 solids refused) fits
this explanation only for a SolidCraft build from 2026-11-18 or later. It
also assumes that SolidCraft's vertex and edge tolerances cover the real
vertex-to-edge distance (at least 0.0022 mm). That is likely, but the file
has not shown it. If they do not, the body is still refused by name.

What it does not loosen. No bound moves, so no solid can keep a gap over
0.01 mm, and no file that states 0.001 mm or less for a solid's context can
give it more than 0.001 mm. A fine body beside a loose one keeps its own
limit (pinned). A solid whose context states nothing keeps the old rule
(pinned), and a solid's limit is never under the old one, so no file that
imported before is refused now.

**Reproduction.** No attachment; the fixture is our own two-body form of
`testdata/models/box.step` (`two_body_box` in
`crates/kernel/tests/step_short_edge/two_contexts.rs`): the box in the file's context and
a copy 2 mm off in a second context that states 1e-5 mm, as SolidCraft
writes them. With a 0.0022 mm gap in the loose body and 0.003 mm stated for
it, main refuses it with the issue's message ("1 of 2 solid item(s)
refused; first #16 at check: a vertex sits 2.200e-3 mm off its edges (limit
0.001 mm; the file states a tolerance of 1e-5 mm, under the least limit of
0.001 mm)").

**Dropped.**
- The context of the first representation that lists the item (the
  length unit's rule), or of the last one. Either could take a looser
  context that lists a fine body too (for example a `SHAPE_REPRESENTATION`
  in the file's context). The least over all of them is never looser than
  any context the item is stated in. Both mutations turn
  `a_body_listed_twice_keeps_the_finer_of_its_contexts` red.
- Heal by moving the vertex onto its edge ends. The vertex is not the
  defect here: the writer states the accuracy that covers it, and moving a
  vertex 2 µm needs a new rule with its own bound. Not needed for this file.
- Raise the 0.001 mm floor. It would loosen every file, the ones that state
  nothing included.
- The loosest uncertainty of the file for every solid. A fine body would
  take a loose body's tolerance (a mutation of this form turns
  `a_fine_body_keeps_its_own_limit_beside_a_loose_one` red).
- A solid whose context states nothing is held to 0.001 mm. Stricter, but
  it could refuse files that import now (a writer that puts the uncertainty
  on another context); kept as before and pinned.
- The edge gap cap (`EdgeGapCap`, #2976) by context too. It is applied
  inside the reader, where the face's context is not known; it stays the
  file's least. The refusal of #6655 is at the vertex check only.
- New wording in the refusal ("its context states"). The text "the file
  states a tolerance of X mm" stays true and keeps the strings that other
  tests and readers match.

**Cost to change.** One function (`VertexGapLimit::for_item`), the map
`contexts_of` and the call in `solidcore_step.rs`. The pins are the tests
in `crates/kernel/tests/step_short_edge/two_contexts.rs` and the unit test
`an_item_takes_its_own_contexts_tolerance_before_the_files_least`.
