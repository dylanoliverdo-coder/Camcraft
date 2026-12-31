## #9400 - The first traverse reads the true top of a declared round

**What was decided.** The check of the first rapid (`FirstTraverseLow`) takes the
top of a declared round from the round, not from its mesh of 32 sides.

- With a side of the mesh on top, a bar that lies is higher than its mesh: 0.24 mm
  at 100 mm, 0.72 mm at 300 mm. The check now uses `RoundBar::top()` of #9335 in the
  frame of the path. So a side plane beside an upright round has it too.
- Generate and the read at the post (`first_traverse_live`) use the same small
  module, `operation/round_top.rs`.
- The top is only raised, never lowered. So no program that was held before posts
  now. The top of an upright round under an upright tool is flat, and it stays.
- The note "Clearance in stock" names the same true top.
- The reads of work that a rotary turns (`first_traverse_low_swept`,
  `first_traverse_low_posed`) take the points of the mesh, and had the same error.
  The issue does not list them. They get 2048 points on each end circle
  (`RoundBar::rims`). The error is then 0.0002 mm at 300 mm, less than the
  tolerance of the check. The solid of #9335 stands outside of the round, so it
  would hold a clearance that is exactly at the top.

**No stamp salt.** A stored path does not read Stale. The post, the CLI and the
status of the operation calculate this verdict again from the world, so a path that
was made before this change is held at the post without a new generation.

**Dropped.**

- A finer mesh for each round stock: it changes the simulation and each stored
  stamp.
- The bar that still stands from a setup before this one, beside an own stock of
  this setup (`standing_top`, #9164). Its top still comes from the mesh: 299.278 mm
  for a bar of 300 mm (measured). It has a different source of points, and a
  follow-up issue has it.
- The round at generate for an operation on the stock that this setup takes from
  the setup before. The uncut stock is one box there, from the mesh, and the job
  has no other source. The read at the post takes the round, and it decides, so
  generate says nothing and the post refuses. A cut stock is read at its true top
  in the two places (#9336). The other checks of that box are a follow-up issue.
