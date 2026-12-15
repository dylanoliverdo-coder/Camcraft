## #5621 - An open drawn chain stays refused by 2D Chamfer, and the refusal says what to change

**What was decided**

1. 2D Chamfer still refuses an open sketch (DXF) chain (refusal 1 of
   #5621). The whole selection is refused, also when closed chains are
   picked with it, as before.
2. The refusal text now says why and what to change: "... is an open
   sketch chain - 2D Chamfer cuts a drawn chain only when it is closed,
   because an open drawing gives no material side; to chamfer an open edge
   of the part, pick that edge on the model (an open model edge takes its
   side from the wall under it), or close the drawn chain"
   (`crates/app/src/operation/chamfer_sketch.rs`, `resolve_plan`).
3. The user guide line on 2D Chamfer sources says the same
   (`site/content/guide/operations/operations-2d.md`).
4. The cut of an open drawn chain with a stated side is not built here.
   It is filed as its own issue, #6689 (`effort:max`).

**Why**

- The issue accepts either result for refusal 1: "2D Chamfer takes an open
  chain with a side ... Or it refuses with a reason that says what to
  change". The old text only said "select closed chains only", which
  gives no way to chamfer the reporter's open edge.
- Both named alternatives now work on `main`: an open model edge chamfers
  with its side read from the wall (#4735), also with Top Z lifted over
  the edge (#5906, refusal 2); a closed band that loses a span cuts the
  rest (#6246, refusal 3).
- The text puts the model edge first. A closed drawn chain is a sketch
  chamfer, and a sketch chamfer gets no edge-break credit (#4649,
  `stock_sim_breaks.rs`): a drawn band that touches a kept model is a
  blocking `StockChamferGouge` at post. So for an edge of a model, the
  model pick is the selection that posts.
- To cut an open drawn chain safely, three new parts are needed: a side
  for each open chain (left or right of travel; `Side` has only
  inside/outside/auto, which an open chain does not define), the open-run
  ride with air entry and exit past each end for a drawn chain, and a
  verification rule that credits the bevel along a drawn open chain over
  a kept model (without it every such cut over a model blocks the post).
  That is a new operation parameter with command, project file, MCP and
  panel parts, plus a gouge-check credit law: a collision law is
  `effort:max` by the effort table, above this issue's `effort:high`.

**Considered and dropped**

- Route an open drawn chain through the open model-run ride and read its
  side from the model wall under it. Dropped: with no edge-break credit
  for sketch chamfers, the bevel into the model blocks the post every
  time, so it would generate a path that can never post; and with no
  model (the drawing is the part) there is no wall and it refuses anyway.
- Credit the bevel of a drawn chain as a model run's break (filtered to
  model walls, as #2435 does). Dropped here: it loosens a gouge check and
  needs its own review as a verification law.
- Keep the old text. Dropped: it does not say how to get the chamfer.

**Cost to change later**

Small. The text is one string. The follow-up feature (#6689) replaces the refusal
branch in `resolve_plan` for chains that carry a stated side.

**Not exercised**

The reporter's real part. The pins use the issue's open three-sided
polyline on the closed-chamfer fixture (`closed_chamfer_open_chain.rs`).
