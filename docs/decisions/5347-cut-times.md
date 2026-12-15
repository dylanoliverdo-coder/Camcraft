## #5347 - The time of each step of a cut

**What was decided**

The cut records the time of each of its steps in one file, prints a Markdown
table of the steps for the release PR body, and prints a report naming the
slowest steps when the total is over three hours.

**What changed**

`cargo xtask cut-times start "<step>"`, then `end "<step>"`, writes one
`start`/`end` pair per step in `gate-logs/cut-times.tsv`. `cargo xtask
cut-times table` prints the table; `cargo xtask cut-times report --threshold
3h` prints the report over the threshold.

**Why**

The v0.29.0 cut ran from the 13:40 UTC line to a tag after 21:30 UTC, and no
record said where the time went (#5153, part 8).

**Considered and dropped**

- A wall-clock log of every process: a manual step list with start and end
  times, written by hand.
- The gate's own step records: they cover gate steps, not the cut steps
  (cut list, merge, release branch, gate, tag).

**Cost to change**

Low. The record format is one `kind<TAB>step<TAB>seconds` line per event, in
the xtask crate. The threshold is a constant of the command.
