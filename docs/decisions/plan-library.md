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
