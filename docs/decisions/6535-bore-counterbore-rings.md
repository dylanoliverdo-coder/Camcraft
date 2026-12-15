## #6535 - Detect holes reads the counterbore ring for a Bore op

**Decided.** Recognition still folds a Z-stepped hole into one hole at its
narrow bore (a Drill op and every saved job read as before). A new read,
`recognize_counterbores`, returns the wide ring the fold drops: its axis,
radius, top, floor and whether it opens at the hole's mouth. Detect holes on
a Bore op swaps each stepped hole whose ring opens at the mouth for that ring
as its own blind hole, and names each ring taken in a new `counterbores`
answer. A stepped hole whose ring is not at the mouth (a back counterbore, a
thread relief) leaves the Bore list and is named in `skipped`. The refusal
"counterbore fold" at Generate now says what to do.

**Cause.** The bug was not specific to a flip. The fold dropped the ring in
every orientation. The flip only decides which side the ring opens on: on the
plate as modelled the D9 rings are at the underside (a Bore from the top
cannot reach them), on the flipped setup they are at the mouth.

**Why.** The Bore op can bore a ring it can see. Keeping the fold for the
Drill op leaves toolpaths byte-identical for jobs that already worked.

**Dropped.** Adding ring fields to `Hole` (about 200 lines with `Hole {` in `crates`:
`git grep -n -w Hole -- crates | grep -c 'Hole {'`, and every Drill record
would change). Listing rings for a Drill op (a drill cannot cut a
D9 ring). Pocket recognition of the ring (a ring is a bore step, not a
cavity; not changed here).

**Cost to change.** Low: one new read and one list filter.
