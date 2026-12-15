## #5367 - Haas: through-spindle coolant before the spindle start

**What was decided.** In `assets/posts/haas.cps`, a section whose coolant
code is stopped by M89 (through-spindle coolant, M88) writes that code in
its own block after `G43 H..` and before `S.. M3` / `M4`. Every other
coolant code (flood M8, shower M7, air M83 / M73) keeps its place after the
spindle start. The section end is unchanged: M89, then M5. The test is
`coolant_followups::haas_starts_through_spindle_coolant_before_the_spindle`.

**Why.** The Haas Mill NGC Operator's Manual (2025, M88/M89
Through-Spindle Coolant, p. 449) commands M88 before the spindle speed. The
old order was slower on the machine, not unsafe. The post picks the code by
its off code (`coolantOff(code) === "M89"`), the same rule that already
pairs M88 with M89 (#1977). Thus a machine file that names the entry
"Through-spindle" or "Through-tool" gets the same order.

**Considered and dropped.** Moving every coolant code before the spindle:
the issue and the manual name only M88, and the change would move each
flood golden. Writing M88 in the same block as `S.. M3`: the issue asks
for M88 before the spindle start, and its own block keeps the order
explicit.

**Cost to change later.** One condition in `startPreamble`. No golden
holds M88 today, so no golden changed. The Classic control path uses the
same preamble and gets the same order.
