## #10046 - An edit of the cutting table loads only the number that it changed

**Decided.** An edit of a tool's cutting table that leaves the running speed
and feed alone loads each of the two on its own: the speed only when the edit
changed the speed of the row in force, the feed only when it changed the feed.

- The row as it was typed is compared, before the hold to the maximum of the
  machine. A row that only the hold moved is not an edited row.
- An edit can put a different row in force without a new number, for example
  when it deletes the row of the document material and the stored `Unknown`
  row takes over. Then a running number that differs from the old row (the
  user set it) is not raised. A number that still is the old row's follows
  the new row, as before.

**Why.** The post refuses a Drill above a general feed that the user lowered.
Each of these edits put the feed back although the user typed no feed, and
the refused Drill posted.

**Dropped.**

- To compare the speed and the feed as one pair: an edit of S2000 to S1800
  then loads F115 over the lowered F80.
- To never load a number that the user set by hand: an edit of the feed of
  the row must still move the running feed.
- To keep a lowered feed for each material over `SetWorkMaterial`: a change
  of the material loads that material's row on purpose (#890), and the
  project file has no place for a lowered feed of a material.

**Cost to change later.** Low: one function, `cutting_rows::loaded_by_edit`.
The project file does not change.
