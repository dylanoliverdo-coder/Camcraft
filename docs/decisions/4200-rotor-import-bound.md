# 4200 - the rotor import bound: record, fixture and pins, no speed change

## #4200 - STEP import: a twisted rotor class that reportedly passed the 300 s bound

**What was decided.** No change to the speed of the STEP import path.
Instead:

1. The single-import time at current main is recorded on the issue, derived
   from the stage table of PR #5187 and a code read of the import path: both
   chord paths (0.005 mm app cap, 0.01 mm) finish in ≈ 235–254 s, inside the
   300 s bound. The reported cancellation came from the filing-head flow
   (≈ 403 s at 0.01 mm) and was removed by #4632 and #5187, unrecorded. The
   447 s figure quoted in the issue thread is the bench wall of two tolerance
   rows in one run, not one import.
2. A clean-room synthetic twisted-rotor STEP fixture (10 faces, 30 KB,
   written from ISO 10303-21/-42 conventions) is committed, with structural
   pins of the rotor-class import flow: one chord plan and one measure per
   tolerance (the fixture does not overshoot at 0.005 or 0.01 mm, so the
   #4632 probe sweeps in full), bounded triangle counts, and the judged
   deviation within each tolerance.
3. A debug timing event is added around the `proved_raised_edge_gap` fold
   (#6304) in `read_step`, the one read stage that no measurement sees.
4. Two findings are recorded on the issue for routing: the `TooLarge`
   terminal refusal versus the module doc's "meshed again at a coarser
   chord" promise - filed as #6906 on the maintainer session's order - and
   the untimed edge-gap read stage (item 3 closes it).
5. The fixture's first cut was a 24-side ring (26 faces, 87 KB). Its corner
   bends fall under the 40-degree crease threshold, so the welder merged all
   side faces into one patch and the G1 seam rule refused to join the
   mesher's collinear corner fragments: 96 split tangent pairs, failing
   `feature_edge_g1_join` and the #2209 pick law on a legitimate
   gentle-corner class. The committed fixture is regenerated at 8 sides,
   which passes the law (0 split pieces); the rule gap is filed as #6930
   for routing and is not fixed here - the test is not weakened.

**Why.** The issue stayed open on a cost model that conflated two bench rows.
The bound is met at current main, so a speed change would fix nothing and
carry verdict risk. What was missing was the record, a committed input that
reproduces the behaviour class (the reporter's file was never attached and
cannot be obtained), and the profiling the issue asks for. Repro-first:
current main gives the expected result, so no fix is invented.

**Considered and dropped.**

- *Raise the 300 s bound.* The issue itself says raising it "is not the
  fix", and it is the maintainer's bound. Unnecessary: both paths are inside
  it.
- *Skip the doomed 2.5e-3 plan by projecting its triangle count* (∝ chord⁻²
  scaling) to refuse faster at 0.005 mm. The projection is an estimate, not
  a proof; skipping on an estimate can flip a verdict (a refusal that should
  have passed, or a pass that should have been refused). The bound is met,
  so the ≈ 65 s saving buys nothing.
- *Extend `loosen()` to `TooLarge`* so an over-cap model re-meshes at a
  coarser chord with the #864 fidelity note. That turns a terminal refusal
  into a reduced-fidelity import: a fidelity-law change (#864, #2976, #689),
  not a worker's call. Recorded as a finding on the issue.
- *A wall-clock pin on import time.* Pins assert verdicts and bounds, never
  wall-clock. The structural pins assert the flow (plan chords in order,
  probe samples below the full measure, judged value within tolerance).
- *Ask the reporter for the file again.* The thread shows no route to it;
  the fixture is the supported stand-in.

**Limits.** The rotor was not re-measured (file unavailable). The stage
table is from 2026-12-02; the kernel changed after that date (solidcore
bump, SC record v5, constrained-mesher cancel fixes — all correctness). The
fixture run at this head confirms the stage flow survives. Headroom against
the bound is 15–21 %; a machine ≈ 20 % slower could still cancel.

**Side observation, not isolated.** A machine-local generator variant
(`--splits 4`) produced a chord-invariant deviation reading (68.5 mm) on
faces that are planar by construction. Cause not isolated between the
generator and the kernel measure; the 24-side cut used the validated
`--splits 2` configuration, and the committed 8-side fixture (item 5)
comes from a different machine-local generator that has no `--splits`.
Recorded here so the anomaly is not lost; a
future isolation pass should print the deviation fields separately and dump
face uv against the knot domain.

**Cost to change later.** If a regression or a slower machine pushes the
import over the bound, the stage table plus the new timing event name the
dominant stage in one run, and the fixture is a committed input to profile
with. Reversing this decision is new speed work filed as its own issue; the
record on #4200 stays true either way.