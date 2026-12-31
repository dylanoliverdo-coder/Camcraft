## #9506 - The slow thread tests of `crates/app` use a small plate

- **What was decided:** the thread tests of `commands_undo` and `mcp` that generate, verify
  or scan again use `testdata/models/plate/thread_plate.step` (M6x1, M8x1.25 and a plain
  hole in a 5 mm plate). They used `interface_plate_y.step`, which has 117,000 facets.
- **Why:** almost all of their time was the import of that one plate and the generation on
  it, in each test again.
- **What the big plate still pins:** its import, its two threads, the hole group and the
  diameter of a threaded hole, a thread that another feature cuts (on an operation and at a
  replacement), its hole centres and its face table.
- **`drill_prior`:** its tests are many small jobs, not one slow part. Two of them do less
  work for the same checks: 257 copies of a slot with one level and not five, and a closed
  block that is made one time and not two times.
- **Dropped:** one import that the tests share. The gate deals the tests of one module to
  different processes, so each process would import the plate again.
- **Dropped:** a faster import. That is product code and not a part of this issue.
- **Cost to change later:** low. Only the name of a fixture and the values read from it.
