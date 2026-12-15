## #6920 - Regenerate the rough-finish and five-axis catalog pins after the #6860 determinism change

**What was decided.** The two drifted golden cases (`3d/rough-finish`,
`multiaxis/five-axis`) are regenerated to what current main builds. No code
change. The change is attributed to PR #6860 (merge c330e9609, issue #4604),
which made the shallow-edge support sampling in
`crates/motion/src/finishing3d/scan.rs` host-independent by replacing
platform libm `asin`/`sin`/`cos`/`hypot` with pure-IEEE polynomial series.

**Why.** The pins were last realigned at 49bec0ae6 (PR #6748) and were green
on the camcraft-local host there (10/10 heavy `example_catalog` tests). The
same lane run at each flagged merge in between, oldest first, shows 9f934aa70
(#6626) green and c330e9609 (#6860) red on exactly the four failing tests,
with 9f934aa70 the merge immediately before c330e9609. The regenerated output
at c330e9609 and e27a66b51 is byte-identical for both cases, so #6860 is the
single cause and no later merge changed these programs further. The
determinism fix is wanted: the new output is the host-independent one. The
two cases' regen tests are heavy-lane `#[ignore]`, and #6860 regenerated only
its own cases (`multiaxis/wrapped`, `first-continuous-4axis`), so the drift
landed unnoticed.

**What was considered and dropped.**
- Reverting or patching #6860: dropped - it would re-admit host-dependent
  output, the bug class #4604 fixed. The drift (arc endpoints at the 3rd
  decimal, about 0.1 deg on tool-axis angles, about 1 % on composite feeds)
  is small, in the deterministic direction, and #6860 passed its own gates.
- Treating it as host drift (pins not reproducible on this host): dropped -
  all 10 heavy tests are green at the regen point on camcraft-local, so the
  pins were reproducible here before #6860.
- #6798, #6757, #6626, #6828 as causes: dropped by measurement - each is
  green in the chain, and the output does not move after #6860.

**What it would cost to change later.** If a future determinism change moves
these programs again, the same flow applies: name the merge, regenerate the
pins, verify the heavy lane. The pins move by a few hundred bytes per event.