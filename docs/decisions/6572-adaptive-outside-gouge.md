## #6572 - Outside containment never floods a part that touches the stock edge

**What was decided.** The Outside containment's reach past the stock edge
(`boundary::reach_past_edge`) now takes the part material that the island
law does not take out again (a whole-part or stock source,
`AreaCtx::blocked` with `islands == false`). Where a piece of that part
lies outside both the area and its holes, it joins the holes, so the grown
shell and the stock reach (`stock + 2r`) never cover it. A piece thinner
than 10 um (the two slicings of one wall) does not count, so every area
whose part is a true hole keeps its old answer byte for byte.

**Why.** With the stock flush with the part (fig8's round +Y end tangent
to the stock box) or short of it, the stock minus the part has the part as
a notch of its outer loop, not as a hole. `holes` came out empty, the grown
shell and the stock reach covered the part, and the 2D Adaptive (Offset
rings fallback, and the Auto plan too) cut rows straight across it. The
verifier convicted every one ("move N cuts past the finish surface"), so
the post was held: the gouge was real, the verdict was right, and the
generator was wrong.

**Considered and dropped.**
- Turning `islands` on for whole-part sources: it would also re-subtract
  the part after a deliberate offset into it, which the keep law
  (DepthLaw::Keep) is meant to judge (boundary_ctx comment).
- A morphological closing of the outer shells: it fixes a point contact
  but not a stock that is short of the part.
- Weakening the verifier: never (Prime Directive).

**Cost to change later.** One function and its one caller in
`crates/app/src/operation/boundary.rs`; the pin is
`adaptive_pass_start::fig8_stock_flush_with_the_part_never_floods_it`
(heavy lane: 80 s in debug, over the 60 s budget).
