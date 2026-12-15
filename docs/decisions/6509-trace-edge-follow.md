## #6509 - Trace edge follow: the path slice

The reporter asked for this slice in chat: Trace follows a 3D model edge
with a control point and can cut part of a loop. Form mills stay refused
(#3369) until the gouge check and the stock simulation read the tool
outline (#3370, #3371).

**What was decided**

- **A record on Trace, not a new kind.** `OpParams::Trace` gets an optional
  `edge` record: `radial` and `depth` (the control point's distance from the
  tool axis and its height above the tip, mm), `side` (`on`, `left`,
  `right`, `outside`, `inside`) and an optional `keep` (two plan points).
  Absent, the Trace is the planar trace, byte for byte.
- **The path law.** The tool stays vertical. In plan view the axis is the
  edge offset by `radial` to the stated side (`camcraft-geometry`'s region
  offset for a closed loop, its side offset for an open chain). Each path
  point takes the height of its nearest foot on the edge (the higher foot
  of a tie), less `depth`. Points are at most 0.5 mm apart.
- **Climb sense.** The material is on the right of the travel (clockwise
  spindle): outside a closed loop the travel is clockwise, inside it is
  counter-clockwise; left of an open chain it follows the drawn direction,
  right of it the travel runs back.
- **Depth passes.** `depth` is reached in steps of the Trace's `stepdown`.
  A stepdown that needs more than `MAX_PASSES` (100 000) passes, and a path
  of more than `MAX_EDGE_MOVES` (5 000 000) moves, are refused by name
  before the path is built (review of PR #6661).
- **Sample bounds.** All picked edges together may take at most
  `MAX_EDGE_SAMPLES` (1 000 000) height samples, that is 500 m of edge
  at 0.5 mm, and `MAX_EDGE_FOOT_TESTS` (500 000 000) tests of a sample
  against an edge segment. Both bounds are read over all picked edges,
  with checked arithmetic, before any edge is lifted. A longer or finer
  pick is refused by name (second review of PR #6661). One merged
  straight move skips at most `MAX_RUN` (1024) samples, 512 mm of edge:
  each step of a run checks every sample that the run skips, so a run
  with no cap costs the square of its length. A longer straight run
  posts as more than one move on the same line.
- **The kept run.** `keep` holds two plan points. A closed loop is cut from
  the foot of the first point forward (in the travel sense) to the foot of
  the second; an open chain keeps the stretch between the two feet in its
  drawn direction. One kept run is for one picked edge. A kept run of a
  closed loop is offset as an open chain in the loop's travel sense, so
  the side sign turns with that sense: outside is the left of a clockwise
  travel and the right of a counter-clockwise one.
- **The gouge law.** An edge-follow Trace is not a mark: `is_mark_kind` is
  false for it and its depth law is `Keep` (the solid law, nothing
  excused). A cut into the part blocks the post unless the model shows the
  cut. The planar Trace keeps the mark law. The keep law holds for an
  edge follow on each source that is the part: the pocket family's
  "no stock region, nothing to keep" reading does not apply, because the
  picked edges are the part's own.
- **The hop plane.** The planner checks the hop plane only against the
  highest point of the picked edges. A rapid at that plane over a taller
  part feature is judged by the same solid law as each other move, and it
  blocks the post (`a_hop_through_a_taller_feature_is_judged_and_blocks_the_post`).
- **The stamp.** The whole edge-follow record (radius, height, side and
  kept run) is part of the operation's generation stamp, after a tag. A
  planar Trace keeps the stamp bytes that it had.
- **The plunge.** Each pass rapids down to `plunge_height` over the higher
  of Top Z and the pass start, then plunges at the plunge feed. Bottom Z is
  a floor: a tip under it is refused by name.
- **Refused by name in this slice:** a 3+2 tilt, a sketch (DXF) source, a
  start or exit pick, 'Do not touch' items, a vertical edge stretch, a side
  that does not fit the chain, an inside offset wider than the loop, a
  retract plane under the edge, and a kept run with more than one edge.
- **File step v100.** A file whose Trace states the record writes v100,
  above every other conditional step (v99 is #6132's document work
  offset, v98 is #4718's floor stock step), so an older reader refuses it
  instead of posting a planar trace that the author did not see. The
  step was v99 until #6132 took v99 on main.
- **Old planner only.** The record is planned by the old Trace planner.
  The path kernel's Trace recipe (#4891) does not plan it yet.

**Why**

- A record on Trace keeps the operation that users and other CAM products
  call a trace; a new kind would repeat the registry, UI and file rows.
- The nearest-foot height is the edge height under the control point,
  which is what the control point follows. The higher foot of a tie keeps
  the tip off the lower of two near stretches.
- The keep law is the strict one. A mark budget is for an engraved line,
  not for a cut whose depth and offset the user types.

**Considered and dropped**

- A mark budget from the control point: dropped. The budget would excuse
  a cut that the model does not show.
- A start and exit pick for the partial loop (#3325): dropped for this
  slice. A pick only moves the start; the kept run needs two ends.
- A viewport pick for the kept run: left for a later slice. This slice sets
  it through MCP `edit_operation` and the UI shows whether one is set.

- One budget for each edge: dropped. The reviewer asked for the bound
  over all picked edges, and a pick of many edges would otherwise pass
  each test alone.
- A Douglas-Peucker merge of the samples: dropped. Its worst case is
  also the square of the run length; the capped greedy merge keeps the
  posted moves of the first review and has a known worst case.

**The 400-line law (second review of PR #6661)**

- No file over 400 lines grows against the PR base `a8eca284b`. The
  PR's additions to such files move out with the concern that they
  touch: the depth law of each kind (`operation/generate/depth_law.rs`),
  the edge-follow door (`operation/generate/edge_trace_op.rs`), the
  typed points that the WCS yaw turns (`operation/wcs_yaw_params.rs`),
  the Trace seed (`operation/kinds_trace.rs`), the 3D drive-chain reader
  (`operation/selection_chains.rs`), the per-chain override doors
  (`operation/types/params_chains.rs`), the tilt record
  (`project/tilt_dto.rs`), the corner-relief conversions (into
  `project/corner_relief_dto.rs`) and the conditional version steps
  (into `project/edge_follow_dto.rs`, which also chains #6132's v99 step). The UI row module is a child of
  the page that draws it. The moved code is not changed.
- In test files, the new `edge: None` field shares a line with the
  field before it, as `tilt: None` already does in
  `operation/tests.rs`.

**Cost to change later**

- The record is additive. A later slice can add the kept-run pick, the
  tilt, the start and exit picks and the form mill without a file step
  other than its own.
