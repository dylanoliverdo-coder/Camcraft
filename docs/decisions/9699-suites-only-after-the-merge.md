## #9699 - The gate plan counts the suites that run only after the merge

**What was decided.** When a changed source file of `geometry` or `cl` selects by Gate
map (#3557), `cargo xtask gate quick` and `--wide` print one line: `ONLY AFTER THE
MERGE`, with the count of the suites of the batch plan that neither plan runs.

- The steps of the two plans do not change. The line is a note.
- The two plans print the same count. A group that the wide plan runs is not in it:
  the plan of the PR names that group as `NOT RUN`, as before.
- The line does not contain `NOT RUN`. The rule of the Wide run (`docs/process/merge.md`)
  reads that word: without it, the quick gate record is also the record of the Wide
  run. That stays true here, because the two plans are the same.
- A suite with a step for some of its tests only is in the count. The line says "as a
  whole".
- When all suites run, there is no line.

**Why.** Before #3557 such a file gave the batch plan with all suites. Now one changed
line in `geometry` can leave 971 of 982 suites (970 of 981 in the issue), and no line said so. The first run of
those suites is on `main`.

**Considered and dropped.** The names of the suites: about 970 names in each plan, and
the count and the reason say what is necessary. The same line for each other crate: such
a file never gave the batch plan, and the order is for these two crates.

**Cost to change later.** Small: one function in `xtask/src/quick_wide.rs`.
