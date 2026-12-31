## #8896 - the helix of a V2 2D Pocket starts at or under the clearance plane

**What was decided.** The kernel's exact helix goes down in whole half turns
at the typed angle. It thus starts up to one half turn over the height that
is asked (the top plus 0.5 mm of air, or the clearance plane where that is
lower). Where this start stands above the clearance plane, `one_pocket` keeps
the count of half turns and lowers the angle, so that the helix starts at the
height that is asked. V2 2D Offset runs the same planner and gets the same
bound. The rule is one function, `v2_helix_start.rs` `under_clearance`.

**Why.** No feed starts above the clearance plane, as in the old planner. The
fitted helix goes down less in each half turn, so it is never steeper than
the typed angle, and no new refusal is necessary. A helix that starts at or
under the plane keeps its typed angle to the bit, so its path does not change.

**The bound is the clearance plane.** The issue names `min(top + air,
clearance)`, and also asks for byte-identical paths with a clearance of 5 mm.
With that clearance the helix of `main` starts up to one half turn over `top +
air`, under the plane. The two cannot be true together. The clearance plane
is the bound, because it is the defect.

**The path says it.** A path with a lowered helix has one note, with the typed
ramp angle and the flattest angle of its levels. V2 Circular has such a note
for the same case.

**Considered and dropped.**

- One function for this rule and `circular_v2_angle.rs` `under_clearance`
  (V2 Circular and V2 Bore). The two use the same count of the kernel
  (`half_turns`) and the same fit, but they answer different questions.
  Circular looks for one angle for all its levels, because it plans, checks
  and names one helix. 2D Pocket plans each level alone, so a level that
  starts under the plane keeps the typed angle to the bit. Circular also
  accepts a start 1e-7 mm over the plane, and this rule 1e-9 mm. One function
  could change paths of Circular and Bore, which this issue does not ask for.

- A bound in the kernel (`ExactHelix`). It is a shared stage: each V2 kind
  would change, and the kernel's law says that the angle is never rounded.
- A shorter helix at the typed angle that starts at any angle of the turn.
  The kernel counts half turns, so that is a change of the shared stage too.
- A refusal by name. It is not necessary: a fitted helix always exists.

**Not in this change.** V2 2D Adaptive and the V2 Trochoidal Slot build their
helix in the same way and have no such bound by reading. They are a separate
issue; the function is in `v2_shared` so that they can call it.

**A stored path.** The stamp does not change. A V2 path is experimental and
cannot be posted. A stored one keeps its high start until it is generated
again; that part of the path is a feed in the air.

**What it would cost to change later.** One function and one call.
