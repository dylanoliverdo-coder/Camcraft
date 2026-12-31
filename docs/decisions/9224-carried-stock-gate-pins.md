## #9224 - the pins of the carried-stock gate of #7469

Tests only. The gate is `proved_holes_stageable` in `generate.rs`: the
holes that a Drill ahead proved open are staged for the law (d4)
acquittal only where the program ahead has a sure grid. The pins are in
`crates/app/tests/predrilled_entry/carried_gate.rs`.

- **Decided:** the job is the one of the review of #9154, on the block of
  the `predrilled_entry` suite. Setup1 drills a hole. Setup2 ("Same as"
  Setup1) takes the stock, drills the Ø6 hole at the centre of the pocket
  and cuts the pocket with the Ø4 end mill that is not centre-cutting.
  **Why:** the earlier world test (`7469-non-cc-plunge-stock.md`, "The
  carried-stock world test was built, measured, and removed") had an entry
  that the law did not read as a plunge. Here the planner goes straight down
  the hole (Z 22 to 16, Z 18 to 12 at X0 Y0), law (d4) convicts the two
  moves, and only the staged holes can clear them: a carried stock that an
  earlier setup cut has no sure grid.
- **Decided:** the gate is held from its two sides by two different jobs.
  - Open by mistake (`prior.sure().is_some()` removed, or read as
    `prior.get()` or `prior.setup_sure()`): the carried job posts.
    `on_a_carried_stock_the_plunge_down_a_hole_of_the_same_setup_is_refused`
    (Zigzag and Waterline), `the_adaptive_arm_holds_the_same_gate` and
    `the_slot_arm_holds_the_same_gate` go red. The Pocket, the 2D Adaptive
    and the Slot arm each have their own call of the gate, and each call
    alone, when opened, turns its own pin red.
  - Shut by mistake (always `false`): the pin is
    `on_its_own_stock_the_narrowest_proved_hole_posts_by_the_staged_hole_alone`,
    with a Ø4.2 drill (the Ø4 tool plus 0.1 mm a side, the least that the
    proof takes).
  **Why:** on its own stock, the same job with the Ø6 hole does not see a
  shut gate. The acquittal by the program ahead
  (`acquit_center_cut_by_prior`) clears the plunges too, because the sure
  grid reads the Ø6 hole as cut under the whole Ø4 disc. Measured: with the
  gate always shut, the Ø6, Ø5 and Ø4.5 holes still post, and the Ø4.3 and
  Ø4.2 holes are refused. So the narrow hole is also the first app pin that
  holds the acquittal in a proved hole alone (the SHOULD-FIX that
  `7469-non-cc-plunge-stock.md` records).
- **Decided:** three pins beside them change one thing each, and each posts:
  a carried stock that nothing cut (the sure grid is still there), the
  centre-cutting Ø4 end mill on the carried stock (law (d4) does not read
  it), and a hole that only the earlier setup drilled (no proved hole, so
  the helix). That hole is the Ø6 one, wide enough for the proof: when the
  proof also reads the drills of the earlier setup, the planner plunges
  down it and the pin is red.
  **Why:** they show that the refusal comes from the gate and from nothing
  else in the job, and that the carried job is refused only for the hole of
  its own setup.
- **Dropped:** a pin for the Pocket3D arm. No job can show its call of the
  gate today: the motion code (`machining3d/predrilled.rs`, `seat`) refuses
  each proved hole for a tool that is not centre-cutting, on each job, with
  the note "pre-drilled entry not used - the tool is not centre-cutting".
  No plunge goes down a hole, so law (d4) has nothing to convict there and
  the staged list has nothing to clear. A change of that call alone stays
  green (the mutation table of the PR has the row). When that refusal goes,
  the arm needs its pin in the shape of the other three.
- **Dropped:** a second setup that is not linked to the first. On this
  block its program cuts the part (the post refuses it for a gouge), so it
  is no clean control. The one-setup job is the own-stock side.
- **Cost to change:** small. The file is one module of the
  `predrilled_entry` suite and reads only its block, its tools and its
  drill. When #9201 relaxes the gate for a hole of the same setup, the
  first pin changes with it: the carried job then posts.
