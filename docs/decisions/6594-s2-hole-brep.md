## #6594 S2 - hole centres from the B-rep cylinder faces

**Decided.**
- The recognizer still finds the holes on the mesh (the same set). After it, `operation::refine_hole_centres` (`crates/app/src/operation/hole_brep.rs`) sets the centre and the radius of each upright hole from the cylinder faces of the import's face table.
- A face is the hole's when it is upright (axis sine at most 1e-9) and its facets overlap the hole's Z span. Its radius and its centre at the hole's middle height must also be within 0.02 mm of the mesh fit. 0.02 mm is the recognizer's own fit limit (`FIT_TOL`).
- Every such face must lie on its own facets within the table's chord plus 0.001 mm (the slack of the load check). All such faces must agree on one axis and one radius within 1e-6 mm.
- Otherwise the hole keeps the mesh fit, with a reason: no table, a table that does not tile the facets, no matching face, a face off its facets, faces that disagree, or numbers that are not usable.
- Only a source that is one model reads its table. A selection, the stock, a radial hole and a boss keep the mesh fit.
- `detect_holes` adds `centre_source`: the count from the B-rep faces, the count from the mesh fit, and the reasons. With `name`, it reads the centres that the operation stores: a stored centre that is not the faces' centre (a list kept from before) reads as the mesh fit, with the reason. A readout for each feature is S4.
- `recognize.rs` does not change, because #7012 changes it now and the file is near 400 lines.

**No stamp salt (a change from the plan).**
- The plan asked for a targeted salt and a digest of the table.
- No generation path detects holes: generation, the stamp and the cache read the hole lists that `OpParams` stores, and `hole_digest` puts every stored centre and radius into the stamp. The scout pack lists the callers: `holes_of`, `detect_holes*` and `detect_hole_groups` are called only from the UI, the MCP and the interactive hole pick, and the plate grid calls the recognizer itself.
- So a saved job keeps its holes and its output until a user detects again. That new detection is an edit of the parameters, and it changes the stamp by itself. A salt would make every saved hole job read stale with no change of its output.
- A mesh-only document (STL, OBJ) has no table, so its holes do not change (`hole_brep_tests.rs`, `tests/mcp/hole_centres.rs`).

**Dropped.**
- Carry the wall facet ids through the recognizer: this changes `recognize.rs` and `merge.rs` (the merges fuse found walls) and gives the same answer as the match by axis, radius and height, which the per-face check then proves.
- Replace the mesh fit with the nearest face without the agreement and facet checks: this is a guess on a corrupt table.

**Cost to change.** Low. The refinement is one function after the recognizer, and the limits are constants.
