# Geometry, slicing and import
**Paths:** `crates/geometry/**`, `crates/kernel/**`, `crates/app/src/geometry/**`, `crates/app/src/commands/import_model.rs`,
`crates/app/src/commands/import_model/**`, `crates/app/src/commands/import_dxf.rs`, `crates/app/src/commands/import_dwg.rs`,
`crates/app/src/commands/import_svg.rs`, `crates/app/src/model_fidelity.rs`, `crates/app/src/model_fidelity/**`, `crates/app/src/mesh_open.rs`,
`crates/app/src/mesh_solids.rs`, `crates/app/src/step_source.rs`, `crates/app/tests/import*.rs`, `crates/app/tests/step_*.rs`
**Overlap:** these globs win against the project-file card. For an import command, also ask the undo question of that card.
**Promise:** a model has the size and shape of its file. A file that cannot be read whole is refused, or the fault is named. An open STEP shell holds the post.
**Flow:** file -> `ImportModel` -> `geometry::import` (STL, OBJ, STEP, SolidCraft) -> `camcraft_geometry::step` -> `machining_mesh` of the kernel -> facets.
Facets -> `slice::slice`, `slice::project`, `slice::material_above` -> `geo2d::Region` -> planners and `verify`. `model_fidelity` carries a mesh error on.
**Who reads its result:** all planners, `verify`, the stock and fixture bodies, face picks, the stamp. Planner and verifier read one `slice` module.
A wrong slice can thus make a wrong path and also a clean verdict.
**Came back more than once:**
- The unit was wrong, or was guessed without a word: #2919, #4100, #4711, #6559. Ask: what happens with no unit, a short unit name, or two units that differ?
- A STEP angle in degrees was read as radians: #2973, #3079. Ask: is there a test with an angle in degrees, also with no unit context?
- A bad mesh came in with no message: #1573 (mesh not closed), #1617 and #1672 (inside out), #2719 (failed check). Ask: what does the user see for a bad mesh?
- A legal file was refused: #2780, #3252, #3298, #3450, #4542, #5119. Ask: is the limit from the file and the standard, or from one sample?
- An import did not end, or used too much memory: #1536, #1602. Ask: does each loop have a limit and a cancel point?
- Solids or blocks that touch were refused as non-manifold: #1407, #2845, #8062. Ask: do all readers of a shared edge use the same rule?
- Metal between the slices of `slice::project` was not in the outline: #5821, #9350, #9360. Ask: does a safety check read this outline?
- The order of the triangles changed the answer: #8488, #8582. Ask: does a cache key or a weld depend on the order?
**Laws:** in `crates/geometry/tests`: `slice`, `slice_bodies`, `mesh_solids`, `step_units`, `dxf_refusals`, `sketch_chains_refusals`; in `crates/kernel/tests`:
`corrupt_input`, `machining_mesh_shortfalls`, `step_short_units`; in `crates/app/tests`: `model_fidelity`, `import_outward`, `import_step_closed_shell`.
