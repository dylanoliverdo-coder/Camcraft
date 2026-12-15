## #2325 - The corner arc touch law: what is not finite is a crossing

**Decided.**

1. *The safe answer is "not a touch".* `arc_touch` takes a pair (corner arc,
   other chord) out of the crossing law when the chord only touches the
   tangent at an end of the arc. A wrong "touch" lets a crossing stand in the
   posted path. A wrong "not a touch" costs one corner its arc: the corner
   stays sharp and the note says so. So each input the law cannot measure in
   finite numbers reads "not a touch":
   - `Touch::of` gives no touch (`None`) for a bracket with a point that is
     not finite. Before, the reach was a `f64::max` fold, which drops a NaN:
     the touch was made with a reach that skipped that point.
   - `Touch::grazes` gives `false` when the chord in the frame of the arc end
     (along the tangent, off the tangent) or its span along the tangent is
     not finite.
2. *One guard in `grazes`, in the frame of the end, not on the four raw
   coordinates.* The radius at the end is a unit vector, so an end with a NaN
   or an infinite coordinate is not finite in the frame: the guard holds each
   raw case. It also holds a case that a check of the raw coordinates does not
   see: two finite ends whose span along the tangent overflows. There the clip
   to the reach fell to the one point `a`, and a chord that starts on the
   tangent line and passes through the arc read as a touch.
3. *The bound is pinned at three levels.* `TOUCH` stays 1e-5 mm. The tests
   write 1e-5 out, so a changed constant fails:
   - the predicate (`arc_touch.rs`): exactly 1e-5 mm is a touch, the next
     number up is not;
   - the law on a posted path (`blend_cross.rs`): a feed 0.9e-5 and 1e-5 mm
     inside the end tangent keeps the corner arc; one step past 1e-5, 1.1e-5
     and 1e-3 mm make the corner sharp, with the note;
   - a pocket from the public generator (`tests/machining2d/arc_touch_bound.rs`):
     a Zigzag row 1.75e-3 mm inside the end tangent of each ring corner arc
     keeps those corners sharp.

**Why.** The review of PR #2323 found that the NaN guard of `grazes` does not
fire for one NaN end (`f64::min` and `f64::max` drop the NaN, the clip becomes
the whole chord), and that the answer was right only because a comparison with
a NaN is false. That is an accident of the arithmetic, not a rule. The same
review found that only two unit tests held the bound.

**Readings.** For a chord with a NaN or infinite end, `grazes` gave `false`
before this change in each case (15 cases in the test: three values, each
coordinate of each end, both ends). The case with a wrong answer was the
overflow: `(-1e308, 0) - (1e308, 0.4)` against the 0.5 mm arc of the unit
fixture read `true`; that chord passes 0.2 mm through the arc. `Touch::of`
gave a touch for a bracket with a NaN at an inner point.

**Dropped.**

- *A check of the four raw coordinates at the start of `grazes`* (the words
  of the issue). No test can fail without it: the arithmetic already answers
  `false` for each such chord. It does not see the overflow. The guard in the
  frame holds both.
- *A panic or a `Result` for input that is not finite.* The caller
  (`arc_cross::crossing_arcs`) already refuses an own chord that is not
  finite and keeps the others out of its grid, so such a chord does not come
  here today. `false` keeps the law total and on the safe side.
- *1e-3 mm exactly in the pocket test.* The rows of a Zigzag pocket stand a
  quarter step inside the ring and four gaps apart, and the smallest corner
  arc is 0.01 mm. Under a gap of a sixth of the radius (1.67e-3 mm) the second
  row cuts the chord of the arc at a real angle, which is a crossing at any
  bound, so the test would say nothing about `TOUCH`. 1e-3 mm exactly is held
  on the posted path instead.
- *A pocket test at, just inside and just outside the bound.* Rings of one
  offset family do not cross, so a feed that stands a chosen 1e-5 mm inside a
  corner arc's tangent does not come out of the generator. The touches that
  it does make are the lattice dip (about 7e-8 mm), already held by
  `corner_arc_radius`.

**Item 4 of the issue** (the words "the unrounded pass" in the #2317
decision): no change. The #2317 entry, now in `RECOMMENDED.md`, reads "After
that no corner is rounded and the classic law (`post_crossing_free`) holds on
the fitted walks", which is what the code does (`blend_cross.rs`: `bans.all`,
then `post_crossing_free` on the fitted walks). An issue branch does not edit
`RECOMMENDED.md`.

**Cost to change later.** Two guards (one `if` each) and their tests in
`arc_touch.rs`. A new value of `TOUCH` changes the constant and the three
tests that write it out.
