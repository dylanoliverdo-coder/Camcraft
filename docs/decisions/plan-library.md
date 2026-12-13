## Local fork decision - Offline process options in camcraft-plan

2026-12-12. This step-zero library has no upstream issue. It lists choices
from supplied facts without changing the app's document format, UI or MCP
tools. See the [job example](../../crates/plan/README.md).

* **Represent each removal separately.** Two passes on one profile can
  have different prerequisites. The caller supplies those links by index,
  including the matching pilot for a hole. Labels cannot establish them.
* **Build a table before searching.** Store compatibility and quote data
  per side, feature and assembly. Cache the search by completed removals,
  side (including grip), reserved feature, current assembly and loading
  count. This avoids simulating every branch. A budget limits the search.
  Finding a finish alone cannot establish the minimum time.
* **Reuse CamCraft types outside the app.** The table uses geometry's
  `Point3` and tools' `ToolKind`. The separate stock helpers use sim's
  `Stock`, `SimOp`, `CarriedStock` and `LatticeTurn`. This avoids maintaining
  parallel types and conversions. The build still includes the native
  geometry kernel. Removing that dependency would require separating
  the geometry and stock interfaces from the planner.
* **Keep observations separate.** Replay can follow a blocked observation
  to check subsequent choices without adding that transition to the search.
  Physical verification, setup confirmation and release remain separate.

### Reusing operation time estimates later

The planner currently reads quoted minutes. The app's
[`op_time::estimate`](../../crates/app/src/op_time.rs) takes a Flecs world
and entity. Keep the operation status, tool gate, cached path lookup and
digest memo in the app. Extract `OpTime` and the pure move and cycle
[`tool_list::tally`](../../crates/app/src/tool_list.rs) into a shared crate
with the move-length calculation, rapid rate, feed fallback, cycle dwells
and finite-value handling. The app can then supply `secs() / 60.0` for the
exact assembly, side and feature. Preserve `None` for unavailable estimates
and charge tool changes separately.

### Step one, measured facts and candidate coverage

* Add a dependency on `camcraft-motion` to reuse its axial and cross-hole
  recognizers alongside geometry's facet grouping. They consume a local
  triangle array once. No app dependency, mesh or path search belongs
  in a list request. Exact face and print extraction remains external.
* Keep availability, dimensions, grip and clearance as evidence. The
  absence of a disqualifying measurement cannot establish fit. Reject
  definite failures and show uncertain choices separately. Only selectable
  transitions with complete fit evidence can witness a finish. Separate
  incomplete pricing from incomplete reachability.
* Compare a frozen inventory with observations through a second input.
  This prevents a missing tool or feature from being silently added by
  the replay. Training counts order alternatives within their status.
  A geometric association alone cannot establish a particular finishing
  method. A site with multiple possible methods still needs resolution.
* A fixed 16-word bit set keeps the copyable state and gives the inventory
  room for 1,024 pieces. Skip allocating tool cells for unreachable
  orientations. The compact ranked list and expanded explanations use
  the same local blocks and memoized successors.
