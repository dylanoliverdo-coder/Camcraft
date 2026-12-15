## #6647 - Pin the proved edge-gap reading of #6319

**Decided.** Two kernel tests and one geometry test pin `proved_raised_edge_gap`. The reading is never under the true gap, on four fixtures whose gap is known by construction. An edge with its own pcurves, over the 0.02 mm cap, is refused by the machining mesh at the chord and at the looser chord, and at import by face. The doc comment says what the bound is on these fixtures and what the reading decides. No code line changes.

**Where it is decided.** `crates/kernel/tests/step_edge_gap.rs`, `crates/geometry/tests/step_edge_gap.rs`, the doc comment of `proved_raised_edge_gap` in `crates/kernel/src/step_edge_gap.rs`, and the fixture `testdata/models/edge_gap/rim_0p030_far_side.step`.

**Why.** The review of #6319 asked for a test with a raised edge over the cap that still refuses, and for a test with an edge that stores no trim. The reading refuses nothing itself. It decides only if a model that the fine pass refuses gets one try at the looser chord, and the mesher measures that mesh again. A mutation that gives a reading under the gap (return `floor`) turns three kernel tests red. A mutation that gives a reading over the gap (return 1 mm) turns two kernel tests, one geometry test and one app test red.

**Dropped.**
- The test with an edge that stores no trim, as the review asked. A record cannot hold an edge use without a pcurve (`OrientedEdge::pcurve` is not optional). The trims pass (`solidcore_trims::cover_gaps`) measures the edge of each bare use against the face's surface and refuses it over the cap. The two box fixtures with no PCURVE in the file pin that the bound gives their true gap, not 0.
- A rim 0.030 mm inside the wall all round. The vertex check refuses it first, so it does not reach the reading.
- The review's optional note that a bound over the tolerance is "the larger, more careful number". A larger reading allows the looser try, so the doc comment says what each direction does.
- A change to the code. The tests found no defect.

**Cost to change.** Tests and a comment only.
