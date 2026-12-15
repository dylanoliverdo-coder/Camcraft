## #6539 - The machine table and face-count readouts say what they hold

**Decided.** The MCP table readout (`load_machine`, `get_fixture_findings`)
gives `null` for the table's Z minimum and adds `"underside": "not stated"`.
The table box itself is unchanged: it keeps its deep slab, which the
collision law needs. `list_features` keeps `faces_total` and adds
`facets_total` (the triangle count) and `faces_basis` (what a face is in
that count).

**Why.** The Z minimum was the table top minus `MAX_FIXTURE_DIM`, a
collision slab and no travel limit. The face count counts planar clusters
of the mesh, so a curved face is one entry for each facet. A STEP import
holds no model face ids, so the real face count is not available.

**Dropped.** Changing `faces_total` to a model face count (no data for it
on a mesh). Removing the `min` key (it breaks callers that index it). A
number for the underside (it would be a made-up limit).

**Cost to change.** Small: one helper (`table_view`) and one output key.
