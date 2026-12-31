## #9432 - The height of "Probe work offset" on a long stock

**What was decided.**
- The height at the touch is read by `Dexel::touch_top` (`crates/sim/src/stock_sim/touch_top.rs`). A grid whose cell is small enough for the probe (an eighth of its radius) answers with its column, as before. On a coarser grid the kept cuts are read on the ray through the touch itself.
- Where a coarse grid has no kept cuts, the probe is refused. The message names the length of the stock, the step of the grid and the reason. This is a model stock whose mesh has a gap (also a gap of less than 0.001 mm, which the post does not hold), and a stock that a setup tilts.
- A closed model stock has its cuts from the first one: `carry::walk` starts it with its mesh (`first_held_for_carry`, #9266, PR #9368). The rows of the model stock pin that for the probe. No second repair of the walk was necessary.
- Two more cases are refused on a coarse grid, because the ray is not exact there: the edge of the block of a later setup within one of its cells of the touch, and a helix that is seen from its side after a turn, where the reader samples it.
- `setup_probe_aim::aim` has one reader for carried stock, for own stock behind a clip and with a pattern folder ahead.
- The stamp of a setup probe gets the salt `setup-probe-on-a-long-stock-9432` only if a cut is ahead and the stock of a setup has a side that is too long for the cell of the probe. On a shorter stock the height did not change, and the stamp stays.

**Why.**
`auto_cell` gives `max(radius / 8, span / 1023)`. The limit on the span keeps the grid small, so a radius cannot make the cell smaller on a long stock. The error had no alarm: the control lets 0.5 mm pass at this probe.

**What was considered and dropped.**
- A finer grid for the full stock: 2000 mm at 0.25 mm is 8000 cells on one axis, over the limit of 4096.
- A fine grid for a window at the touch: each setup can turn the stock, so the window must go back through each turn, and the walk would run two times.
- Without kept cuts, the one height of the nine columns around the touch (the first form of this PR): a slot of 2.5 mm on a stock of 3000 mm lies between two rows of columns. Each of the nine then has the uncut top, and the program posted with Z20.0 for Z19.6.
- A smallest cutter for that read (1.42 cells): it is right for flat cutters only, and the reader does not know the cutters. The cost of the refusal is small: repair the mesh, or set a box as the stock.
- A refusal for each touch on a long stock with a cut ahead: the kept cuts give the height, and a legal job would stop.
- The lowest of the columns around the touch as the height: it is on the safe side for the cuts, but wrong by the full height of a wall when the block stands under the touch.

**What this does not change.**
The probe has a ball. With a wall nearer than its radius, the ball stops on the edge of the wall, above the floor that the program expects. The setup then cuts too high, not too deep. This is the same on a short stock.

**Cost to change later.**
Low: one function in `camcraft-sim`, one caller, one salt.
