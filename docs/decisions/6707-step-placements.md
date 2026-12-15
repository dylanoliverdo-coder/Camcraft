## #6707 - STEP: refuse a body that the file's assembly moves or repeats

**Decided.** The STEP reader reads the file's product structure (`solidcore_record::step::product::read`) and expands it into body placements (`solidcore_ops::placed_bodies`). Each solid or sheet item that it reads must be placed one time at the identity, or not be placed by the structure. Otherwise it refuses that item by name, so the import refuses the file:
- one placement that is not the identity: "body #<id> '<name>' is placed by the file's assembly at another place (moved by x, y, z mm[, and turned]): assembly placements are not imported yet".
- two or more placements: "body #<id> '<name>' is placed <n> times by the file's assembly: placed copies are not imported yet".
- a structure that cannot be read or expanded: "the file's assembly structure cannot be read (<why>), so the place of body #<id> '<name>' is not proved".

The identity holds to 1e-9 in each entry of the turn rows and 1e-6 mm in the translation. An entry that is not a number is not the identity. This PR covers the STEP case of #6707. The `.sc` case is #6710.

**Where it is decided.** `crates/kernel/src/step_placement.rs`, with a hook in `crates/kernel/src/solidcore_step.rs` (`read_guarded`, beside the angle-unit refusal). Both importers use it: the model import of the app and `camcraft_tools::mesh_body::MeshBody::from_step` (tool and holder bodies).

**Why.** An assembly STEP file keeps a part's solid one time, in the part's own frame, and places it by its occurrences. The topology reader builds each solid item in its own frame. Before this PR, a part placed at z 20 imported at z 0, and a part placed at x 0 and x 60 imported one time, with no note. Measured on our own files from solidcraft-cli 0.62.0, on CamCraft `main` and on 0.31.0. A probe read the product structure of all 46 tracked STEP files, the CheckStand STEP copy and our test files. Each tracked file places each body one time at the identity, or has no product structure. The structure reader returned no error on any of them. The structure's body ids equal the reader's solid and sheet item ids in every file. So no tracked file changes.

**Dropped.**
- Apply the placements. solidcore has the parts: `placed_bodies` gives each placed copy with its world matrix, and `solidcore_ops::Body::transform` moves a kernel body. That needs a transformed record for the mesh, one solid for each copy (today an item id names one solid), the names of #4127, and the answer to question 3 of #6574. A refusal is also the safe fallback for an exporter that writes a placement backwards.
- Test for assembly entities by name (`NEXT_ASSEMBLY_USAGE_OCCURRENCE`, `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION`). A file can have them at the identity, as `identity.step` (one link at (0, 0, 0)) has, and it imports in the right place. The rule keys on the computed placement.
- Read a file whose structure cannot be read as before. Then no placement is proved, and the body can stand at another place.

**Cost.** A vendor STEP assembly (a vise, a holder, a fixture plate) with placed parts is refused now. Before this PR it imported with its parts at the wrong place. The user guide (`docs/user-guide/vendor-fixtures.md`) says what to ask for.

**Cost to change.** One module and one call. When the reader applies placements, `Placements` gives the matrices, and the four refused fixtures become its pins.
