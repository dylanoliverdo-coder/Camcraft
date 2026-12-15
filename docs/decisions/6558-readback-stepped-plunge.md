## #6558 - read-back `coverage` matches each step of a stepped plunge to its own read feed

**Decided.** The walk of rule `coverage` (`crates/gcode/src/readback/coverage.rs`) tries the first point of a
planned cut at each later place where the read path passes it, inside the same window and in order, until
the rest of the planned cut follows on a continuous read path. Before, it took only the first place. In a
stepped plunge (feed to Z4, rapid up, rapid down to Z6, feed to Z2, ...) the start Z6 of the second step
also lies on the feed to Z4 of the first step, so the walk anchored there, found Z2 only on the next read
feed with rapids between, and reported the step as not cut.

**Why.** It is the smallest change that keeps the rule as strict as before: every point of a planned cut
still lies on a read cutting move, at or after the cursor, inside the window, and the points after the
first still follow on a read path with no other move between. A program that skips a step, or does it at
rapid, still fails by name (`stepped_plunge` tests). A cut that was covered before is covered at the same
place (the first place is tried first). Only a false miss can turn into a match, and only at a later read
position, so the planned order is kept.

**Dropped.**
- A change in `matcher.rs` (`plan-match`): that walk goes program to plan and does not check continuity;
  it passes the stepped plunge already. The false finding is in `coverage` only.
- Skipping read moves that are already matched: the read feeds of a finishing pass can rightly cover more
  than one planned cut, so "used once" would be a new rule and could fail correct programs.
- A full read of the catalog program `2d/contour-tabs` in a `camcraft-gcode` test: its plan needs the CL
  path that only `camcraft-app` makes, and no app test runs the read-back on `main`. The pinning test uses
  the same move sequence (lines 70 to 77 of that program) at one XY.

**Cost to change later.** Local to `cover_cut` / `follow` in `coverage.rs`; the work counter still bounds
the retries (one retry per place of the first point inside the window of 64 read moves).
