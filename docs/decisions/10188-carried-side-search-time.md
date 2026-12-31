## #10188 - The search for thin metal reads only the cuts that can change its answer

**What was decided.** The search of #9670 for thin metal between two walls keeps each rule, each
place that it looks at and each limit. It only stops asking cuts that cannot change the answer:

- A cut whose path is further from a cell than its radius (and the 0.02 mm that the search looks
  beside a crossing) is not asked in that cell. The distance to a path changes by no more than the
  step between two places, so this is exact. Blocks of 8 x 8 cells do the same first.
- An arc is compared with its full circle before its nearest place is found. No place of an arc is
  closer than its circle.
- One cut on one level that takes all metal within 0.02 mm of a crossing answers for the 64 places
  round it.
- The cut that ended the last question is asked first in the next one.
- The box in Z stops at the first cut that shows that nothing in a cell stands further out.
- A side whose metal stands at the rim of the blank ends there. No metal can stand further out.

**Why.** A 2D Adaptive is thousands of arcs, and the index gave each of them to each cell, because
the box of an arc is the box of its full circle. The search then asked up to all cuts at 64 places
round each of 52 000 crossings: 6.6 thousand million questions for the job of the issue. Each
bound has its proof in the code, and a test that the answer near the bound is the same.

**Considered and dropped.**

- A time limit or a smaller limit of pairs: the check would then hold less metal, or more, than it
  does now. The issue says that the search is right to be there.
- Fewer places round a crossing, or a larger grid: the same reason.
- A tighter box for arcs in the index of the cuts (`cut_reach_index`). It helps each reader of the
  index, but the exact column read uses the same boxes. That is a change of a different check, and
  it is not needed for this one.
- To keep the answer in the project between two sessions: the first operation would stay slow.

**Cost to change later.** Low. Each bound is in one function of `side_feature`, `side_feature_near`,
`side_search` or `carry_bounds_z`, and to remove one changes only the time. The tests count the
questions, not seconds. The first operation of the job of the issue takes 1.3 s now, not 140 s. It
is not back at the 0.2 s of the time before #9824: the search itself stays.
