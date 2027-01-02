## #9355 - 2D Adaptive: the microlift plan's crossing check reads only the pairs that decide, and has a budget

**What was wrong.** A 2D Adaptive round a 24-sided boss (R5, 3 mm tool,
15 % load) gave no answer for minutes. The growth of the cleared area was
not the cause: it was inside its three budgets (`adaptive/budget.rs`) and
took seconds. The time went into the step after it, `lift_coarse::coarsen`.
It thins the chords of the cutting pieces and asks which thinned piece
crosses another walk. To answer, it listed every crossing pair of chords of
all walks. A grown spiral rides the same walls every revolution, microns
apart. So the pairs grow with the square of the revolutions. Counted on one
corner of the issue's job: 364 pieces, 82,244 chords, 753 million pairs
read, 113 million crossings kept in a list (1.8 GB), 44 s; then 4 s more
for a second round. Nearly all of these pairs are between two unthinned
pieces, and the caller drops them.

**What was decided.**

1. `guard::crossed` answers the question that the caller has: which
   candidates cross. It reads only the pairs of an undecided candidate, and
   stops at the candidate's first crossing. No list is kept. The grid, the
   crossing law and thus the answer are the same as before. The same corner
   reads 0.2 million pairs in 0.1 s.
2. `guard::crosses` reads the signs before the distances of the ends. The
   answer is the same. Most pairs end at the signs.
3. A fourth budget law: the pairs read are counted for each area, and past
   `PAIRS_MAX` = 2,000 million the area is refused by name. The Offset rings
   (or a trochoid) then cut it, as for the other three laws. The count does
   not depend on the computer.
4. The check asks for a cancel at each chord that it reads, because one
   dense cell can hold them all. The schedule of the pieces asks at each
   piece. Before, a cancel had no effect there.

**Calibration.** Release, pairs read by one area:

| Jobs | most pairs in one area |
|---|---|
| the 24-sided boss of the issue | 0.2 million |
| the 80 slowest of 1,300 random jobs (3 to 64 sides) | 6.1 million |
| 29 jobs that took more than 60 s before | 11.6 million |
| a 30 x 30 mm pocket, 3 mm tool, 2 % load (1,497 pieces) | 36.4 million |

The limit is 55 times the largest of these. It is there for a shape that
nobody has seen, and it stops the reading after some eight to ten seconds. No job in
these sets is refused by it.

**Considered and dropped.**

- *A budget alone.* On `main` jobs that end after 100 to 1,200 s spend most
  of the time in this check. A budget that stops the job of the issue would
  refuse them too, and some of them keep an Adaptive path. With the repair
  they end sooner with the same path.
- *A refusal that keeps the unthinned chords* instead of the Offset rings.
  It is a silent change of the path at a threshold.
- *A finer grid.* The chords of one wall are microns apart, so no grid
  separates them. A different grid can also change which nearly collinear
  chords are compared, and so the path.
- *A wall clock.* The result would depend on the computer.

**Cost to change later.** One constant and the function `crossed`. The tests
in `adaptive/crossing_budget_tests.rs` hold it to the full pair list.
