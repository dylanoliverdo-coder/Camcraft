## #9501 - The fig8 golden files take the shank warnings of #9000

**Decided:** Six of the ten fig8 golden files of `pocket_pass_start` and `offset_pass_start` are recorded again. The other four did not change. Only `ShankHit { part: false }` lines are added. No move and no note changes. The law of #9000 (`sim::verify::wide_reach`) does not change.

**Why:** The new warnings are correct. EM-0800-4FL has a cutter of 8 mm, a shank of 10 mm and a flute length of 20 mm. The last level is at Z 1.5 and the top of the stock is at Z 22. The bottom of the shank is then at Z 21.5, which is 0.5 mm under the top of the stock, and the shank is 1 mm wider than the kerf on each side.

A separate simulation, which uses no CamCraft code, proved it: a height map of the stock with cells of 0.1 mm, cut by the moves of the golden file. In the ten files, the shank is in uncut stock on each move that has a warning, by 0.96 mm or more on the new ones. No move without a warning has the shank in stock.

| Golden file | New warnings |
|---|---|
| `kernel_pocket2d_fig8_zigzag.cl` | 386 |
| `kernel_pocket2d_fig8_rings_outside.cl` | 366 |
| `kernel_pocket2d_fig8_waterline_auto.cl` | 303 |
| `kernel_pocket2d_fig8_waterline_outside.cl` | 303 |
| `kernel_pocket2d_fig8_waterline_inside.cl` | 9 |
| `offset2d_fig8_outside_arc.cl` | 8 |

**Considered and dropped:**

- A longer tool in the tests. The files would then not show the reach of the shank, and each move would have to be compared again.
- Golden files without the warnings. The warnings are the part of the output that tells the user about a collision.

**Cost to change later:** Test data only. Record the files again with `WRITE_GOLDEN=1`.

## #9507 - A post that ends before its stop must be refused at the write

**Decided:** The stop probe accepts a post that ended before its stop, but only if `publish` then refuses its files with the stop as the reason. At least one stop of each case must come during the post.

**Why:** The probe measures the time of one post and stops later posts at each tenth of it. A later post can be faster, and its check has then correctly passed. The rule that protects the user is that a stopped post writes no file. The probe now checks that rule.

**Considered and dropped:** A stop at a record number and not at a time. The probe measures the time to the end of the worker at different times of the post, and the stages without records would not be read.

**Cost to change later:** Test code only.
