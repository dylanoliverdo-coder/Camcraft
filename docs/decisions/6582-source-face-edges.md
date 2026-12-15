## #6582 - a tangent edge between two source faces is a feature edge

**Decided:** when the import knows each facet's source face, the pick graph
and the viewport wire treat the boundary between two different source faces
as a feature edge, also where the faces are tangent (a fillet meeting its
wall). Inside one source face the 40-degree crease rule of #692 stays, so a
faceted cylinder wall still shows no seam. A mesh with no record (STL, OBJ, a
reopened STEP project) gets exactly today's graph and wire.

- **One partition, one helper.** `pick::SourcePartition` is facet -> source
  face, read from the runs of facets the records already hold
  (`face_ranges::FacetRange`). `pick::source_partition(world, &entity)` is the
  one place that picks the record: the STEP B-rep face table (#6594) first,
  then the SolidCraft face record (#3915). Each is handed out only while
  fresh for the facets that stand (their own `of` laws). A partition is
  read only over facets it tiles; over others it is no partition.
- **The rule.** In `feature_graph::is_feature_edge`, a two-facet crease whose
  facets lie in different source faces is a feature edge (after the sliver
  test, before the in-patch crease test). The topology (`Features`), the
  chains, the runs and every id are unchanged: the rule only adds edges to
  `FeatureGraph::edges`, so feature points, arcs, names and the pickable
  chains follow from it.
- **Welded faces unchanged.** `WeldedFace` and face/patch selection do not
  read the partition: a click on a face picks what it picked before. The
  welding already splits a flat from its fillets (#5890), and changing it
  would change stored `Face`/`Patch` picks.
- **Caches.** The content cache key is `(facets digest, partition digest)`;
  the allocation cache matches the facet allocation and the partition record
  (by `Arc` identity, held while the entry stands). The same facets with and
  without a record never share a graph.
- **Viewport.** `GpuPart` carries the partition of a model part;
  `geometry::feature::feature_edges_split` draws a smooth seam when the
  partition says it joins two source faces. The scene gate holds the record
  (identity) and digests its runs (content).

**Call sites.** With the entity, they pass the partition: `pick::graph_of`
(selection, `check_pickable`, circle centre, the UI's tangent band),
`pick_bodies_of` (hover and click, box pick, `all_pickable`),
`feature_names_of`, MCP `list_features`, the `.sc` chain follow of
`UpdateModel` (#4215: it builds the partition from the record it already
has), and the viewport's model parts. With triangles only, they keep today's
rule: `feature_graph`, `feature_graph_cached`, `feature_graph_shared`,
`PickBody::new` and `feature_edges_of` (tests and callers without an entity),
and the wire of stock, fills, the machined stock and the tool.

**An edge pick falls back to the next narrower unit that is all feature
edges (review of #6725).** On a fillet whose tessellation ends in fans (the
sloped fillet of `filleted_block` at X +20), the fan's own seams meet the
tangent boundary at the apex inside one smooth band. The band rule of
`feature::chains` joins them into the boundary's tangent chain, and on one
seam even its run. A pick there would store a chain that runs along the
mesh's triangles, which `check_pickable` refuses but the viewport click did
not check, so a Contour could follow seams inside the fillet. Now
`feature_sel::edge_selection` stores the unit asked for when it is a feature
chain (`is_feature_chain`), else the next narrower one that is: Chain, then
Run, then the single Segment. The hover highlight reads the same function,
so it shows what is stored.
- Why: the chain law (`feature::chains`, its ids) is not changed. A unit that
  was already a feature chain keeps its id, so no stored pick moves (pinned:
  every feature edge, every unit, with and without a record). Only picks that
  `check_pickable` would refuse change, and they become ones it accepts.
- Dropped: changing the band rule to stop at a source-face boundary (it
  would move chain ids that documents store); refusing the pick (the user
  sees an edge and cannot take it).

**Coplanar source faces meet on no edge.** The wire and the pick graph skip
the source-face split where the two facets are coplanar (unit normals
within `geometry::feature::SOURCE_SPLIT_MAX_COS`, 1 - 1e-9). The topology
has no edge between two coplanar facets, so the wire would otherwise draw a
line (a Split Face of a flat) that no click can land on. Both sides use the
float normal test, so the pose of the part does not change the answer.

**Not done:** a boundary between two coplanar source faces is neither drawn
nor pickable (above). The B-rep table is not saved in the project file yet (#6594 S1b),
so a reopened STEP project shows today's edges until it is imported again.
Exact centres and edge rides stay with #6594's later slices.

**Dropped:** a per-facet `Vec<u32>` copy of the partition (a walk of every
facet per frame for the hover pick; the runs are already there); building
the graph's features uncached for a partitioned mesh (the graph already
assumes the cached features' facet order is the mesh's); splitting welded
faces by source face (changes face picks).

**Cost to change later:** the partition is one type and one helper; a saved
B-rep table (#6594 S1b) needs no change here.
