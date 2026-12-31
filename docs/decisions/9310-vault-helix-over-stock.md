## #9310 - Circular: a vault helix under stock over Top Z is repaired by the rule of #9269, and gets its own pins

**What was decided.** No change of the generator. The limit that this branch had
for each turn of a helix, its salt and its note are dropped. The branch keeps the
pins: the jobs of the issue and the deepest jobs that were found, in the motion
crate and in the application.

**Why.** Two helixes on the same circle had different slopes, because the levels
of the stock over Top Z and the levels of the bowl are two ladders with different
steps. A steep turn over a turn that was steeper still cut its own drop: 4.79 mm
with a 3 mm stepdown. Point 7 of the #9269 decision (a lifted helix over a steeper
last turn drops one stepdown in each turn) is on `main` now, and it reads these
helixes too. The text of that decision still names this issue as an open limit.

**What was measured on `main` `d4d134efe0`.** Pass start Outside, stock over Top Z,
a height map of 0.25 mm that is not part of the generator. "Deep" is more than one
stepdown.

| Jobs | One stepdown | Refused by name | Deep | Deep before #9269 |
|---|---|---|---|---|
| 1200 random, Helix entry | 794 | 406 | **0** | 108 |
| 240 round, Helix entry | 215 | 25 | **0** | 156 |
| 2880 round, each entry and transition, the two kinds of tool | 2728 | 152 | **0** | not read |

Each refusal is "helix entry: the descent at ... crosses the descent of an earlier
ring at a shared depth".

**The jobs of the issue, in the application.**

| Radius | Stepdown | Before #9269 | On `main` |
|---|---|---|---|
| 11.061 | 0.980 | 1.597 mm, posts | one stepdown, posts |
| 18.409, Clearance and Retract | 1.654 | 1.760 mm, posts | refused by name |
| 12.821 | 2.244 | refused by name | refused by name |

The fourth job of the issue has no recorded inputs.

**Dropped.**

- The limit of one stepdown for each turn, with a read of the finished path. It
  changes no job that `main` posts in these sweeps. It gives a path to 134 of the
  583 jobs that `main` refuses. That is no safety repair: a refusal is visible, and
  it names a smaller helix, a wider stepover or a different entry. It would make
  each such path two times.
- A salt of its own. `stamp_9269` takes each vault, so a saved path with the deep
  cut reads Stale once already.

**Cost to change later.** Low: this change has test files only.
