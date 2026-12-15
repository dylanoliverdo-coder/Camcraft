## #6594 - the measured gap of each B-rep edge (the slice before S3a)

**Decided.** The STEP import measures each edge of each solid, and the face table keeps the result as `BrepEdge::gap_mm` (owner decision O4, plan item M5).
- The import calls `step_edge_gap::measured_edge_gaps` once for each solid that it built (`kernel/src/solidcore_step.rs`, the build loop), with the import's own `stop`.
- The gap of an edge is the kernel's proved bound on its trims (`edge_trim_gap_bound`, the bound that `proved_raised_edge_gap` already uses). It is never under the widest gap that the trims pass measured. A use of an edge without a trim gets a bound of 0 from the kernel, and the trims pass holds the gap of that use.
- `None` marks an edge that was not measured, so it is never a guess. This applies when the bound is not proved, when the edge tolerance is not a finite positive number, when the record has more than `MEASURED_EDGES_MAX` (2048) edges, when the floor is not a finite length, or when `stop` was set.
- A sheet's edges are not measured. A solid not read from STEP has an empty list.
- The project file writes the gap as the optional `gap` field of an edge. An older build drops the field. A file without it reads as "not measured". The load check (`list_check`) refuses a gap that is negative or not finite, and the load then drops the table with its note.
- `model_brep` adds `edge_gap_mm`: the edges measured and not measured, and the largest gap, over all edges and for each curve kind.
- There is no output change and no stamp. No generator reads the field yet. S3a will read it.

**Finding for S3a.** On the plate, `model_brep` reads 282 edges, and the import measured all of them (`tests/mcp/model_brep.rs`, `the_interface_plate_tiles_its_facets_and_keeps_its_cylinders`). The widest line gap is 0.0089 mm and the widest circle gap is 0.00999 mm. The kernel proves the bound within the edge's stated tolerance (its `within` argument is the proof budget, and it is not added to the result), so a proved bound is never over that tolerance. On this file, the measured bound gives S3a little room under 0.01 mm. S3a must read the gaps per edge, not only the widest.

**Why.** On the plate, every line and circle edge states 0.01 mm, which uses the whole exact-ride budget (O4). The measured gap is the number that S3a needs. The bound is an upper bound, so a ride budget that uses it errs on the safe side.

**Dropped.**
- Measure in `geometry::step::faces::build`: that function has no stop token, and a stop token there would mean a change in `step.rs`, which open PR #6644 also changes.
- The whole-file `EdgeGap::widest_mm` as the floor: it holds the raised-edge readings of every edge, so one wide edge would close the budget of every other edge.
- Measure only the line and circle edges: the kernel does not know the curve kinds of the view, and the limit already bounds the time.
- No limit on the number of edges: the bound has a cost that this repo cannot see (the solver source is external), and a measuring stage that is not timed was the largest part of the read on a twisted rotor (#4200).

**Cost to change.** Low. One kernel function, one optional field, one readout block. A different limit is one constant.
