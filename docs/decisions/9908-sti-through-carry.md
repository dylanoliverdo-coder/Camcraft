## #9908 - Carry declared wire-insert bore credits across setups and extend through-bore floor into clear air below exit

**What was decided.**
1. In `crates/app/src/stock_sim_plan.rs` and `crates/app/src/stock_sim_insert_reach.rs`, store `(InsertBore, Option<f64>)` (`Some(exit_z)` for through holes, `None` for blind holes) on `Planned::insert_bores` and extend each through bore's `floor` via `reach_through_bores` to the deepest upright on-axis non-rapid drill move ahead of the thread in the same setup (applying in both single-setup and flipped programs) ONLY when:
   - the drill's true physical radius lies in `(b.nominal, b.major]` (reaches the insert ring without exceeding the declared major radius), and
   - `ring_clear_below` proves the model solid has no material in the ring `[b.nominal, b.major]` between the thread's exit face `exit_z` and the deeper drill floor (checked by both triangle overlap and vertical ray parity).
   Otherwise, the bore keeps the thread's own floor.
2. In `crates/app/src/stock_sim_carry_credits.rs`, replace the `Mapping::Identity`-only insert credit in `credit_face` with `insert_on_face`, rejecting non-sane bores upfront, transforming endpoints through `setup_relative::transform_between`, rejecting bores rotated out of alignment with the judged frame's Z axis, and crediting the opposite face only for through bores (`exit_z.is_some()`).

**Why.**
A through wire-insert hole opens in both faces of a flipped part, and its tap drill breaks out into waste stock below the part exit deeper than the thread's own exit run-out.
Restricting floor extension to drills that physically reach `(nominal, major]` and to clear air below the thread exit guarantees a second feature on the same axis (such as the lower ear of a fork) keeps its full model verdict in both single-setup and flipped programs.
Gating opposite-face credit on `through` ensures a blind insert bore cannot mask an overcut entering from the opposite face.

**Considered and dropped.**
- Extending the floor without checking model clearance below the thread exit or without a lower radius bound on the drill: dropped because a deep drill through a two-ear fork could falsely credit an overcut in the lower ear.
- Extending `camcraft_sim::stock_sim::InsertBore` with a `through` field: dropped to keep the change strictly within `camcraft-app` without widening `camcraft-sim`'s public struct.

**Cost to change later.**
Low: confined to `stock_sim_plan.rs`, `stock_sim_plan_placed.rs`, `stock_sim_carry_credits.rs`, and `stock_sim_insert_reach.rs`.
