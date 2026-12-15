## #3867 - Ring links: pin the edge route of the pass link

**What was decided.** Option 1 of the issue: keep the edge route in
`crates/motion/src/machining2d/ring_links.rs` (`link`, the `Err(why)` arm
that calls `edge_route`) and pin it with a named test,
`edge_route_keeps_the_clamp_links_down` in
`crates/motion/tests/entry_links/pass_start_levels/ring_links.rs`. The test
plans the disc in the 80 x 50 box with the clamp of `lift_reason_is_named`
(Inside and Outside), and asserts: at most 2 lifts (Inside) and 1 lift
(Outside); no avoid hit on the clamp; no overcut of the band (shape mask);
no crossing planar feeds. The clamp spec and plan moved into two helpers,
`clamp_spec` and `clamp_plan`, that the two tests share.

**Why.** A probe on `main` `862be6196` showed that the branch is reached:
the clamp case takes the edge route on links blocked by the fixture, by a
planned cut and by the band edge. The disc and dog-bone cases do not reach
it. With the edge route taken out (the found walk replaced by
`Err(why)`), the clamp plans lift 3 times (Inside) and 26 times (Outside),
against 2 and 1 with it. A real part needs the branch, so removal (option
2) would add lifts. The old test `lift_reason_is_named` failed under that
mutation only through its note assertion on Outside, and not on Inside;
the new test names the edge route and fails on both sides.

**Dropped.** A unit test of `link` or `edge_route` inside the crate: it
needs a `PathBuilder`, a `Motion` and a `Cert` built by hand, and
`ring_links.rs` is at 396 lines. An exact lift count (`==`): an upper
bound catches the removal and does not break when a later change keeps one
more link down.

**Cost to change later.** If a planner change makes the clamp case lift
more for a different, named reason, the bound in the test moves with a
note of that reason.
