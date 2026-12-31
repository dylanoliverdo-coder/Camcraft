# Issue #9769: Leaning cuts leave standing stock over their tilted flute volume in law (d7)

## What happens

Law (d7) (`sim::verify::rapid_stack_lean`) called `Rest::new(path, ...)` over the whole toolpath and checked standing stock with `rest.surface_before(q, at)`. `Rest` treats every cutting move as a vertical 2D disc clearing the entire infinite column above the move's tip. When an earlier cut leaned, any uncut stock standing above that leaning cutter read as air, hiding `ShankHit` collisions when a wide holder later turned or traversed through that standing metal.

## Choices made

1. **Separate upright and leaning cuts inside law (d7) rather than modifying `Rest` globally:**
   - *Chosen:* Keep `Rest` untouched for law (c) and upright cuts, pass a view of the path with leaning cuts converted to `Rapid` (preserving move indices and `bodies`) to `Rest::new`, and track leaning cuts separately in `LeaningCuts` (`rapid_stack_lean_cuts.rs` + `rapid_stack_lean_sweep.rs`).
   - *Dropped:* Changing `Rest` itself, which other laws rely on for upright column behavior and which would risk breaking unrelated tests outside (d7).
2. **Exact swept tilted cylinder + ball-nose sphere coverage along vertical lines `(qx, qy)`:**
   - *Chosen:* Intersect each leaning cut's swept flute cylinder (`s0..s1`) and ball-nose hemisphere (when `corner_r == radius`, `tip_angle == 0`, `flute_len >= 2*radius`, no `outline`/`pilot`/`undercut`) along `(qx, qy)` using analytical 2D stadium/circle XY support and ternary Z-extrema search; for turning/arc cuts, subdivide with `midpose::even_intervals` and make each piece smaller by the most that the real tool stands off it, plus the exact tool at the two ends of the move (choice 4). Acquit a placed rapid band point `q` only if upright `Rest` cleared below it OR earlier leaning cuts continuously cover its `[low, high]` Z-interval below standing stock.
   - *Dropped:* Over-approximating leaning cuts by an upright bounding box or axis-aligned capsule, which would still over-clear metal and hide real strikes, or skipping swept-air credit altogether, which would falsely convict legitimate rapids passing through air cut by an earlier tilted pass.
3. **Scoped staleness salt (`stamp_9769`):**
   - *Chosen:* Add `leaning-cut-rapid-stock-9769` under `#3704` for the leaning operations covered by `stamp_9056::applies` (`Section::MultiAxis` outside `Undercut | Radial | Rotary | Revolve`, plus `Finish3D` with `holder_tilt`), and check `five-axis.camproj` / `example_catalog`.
   - *Dropped:* Bumping `GENERATOR_OUTPUT_VERSION` globally, which would needlessly churn upright 2D/3D/turning projects.

4. **A cut never clears more than the real tool cut** (the pre-read of PR #9812, https://github.com/NeoTech/Camcraft/pull/9812#issuecomment-8177064066):
   - *Chosen, arc:* each piece of an arc is smaller by the tolerance that its chords are cut by, at the ends of each step too, because those stand on the chord and not on the arc. In a turn it is two times that tolerance: the place with the same pose also slips along the arc. An arc at the limit of its chord count (`MAX_ARC_CHORDS`) can be farther off than the tolerance, so it clears the tool at its two ends alone. The first version measured the distance from the middle of a chord to the middle of the same chord, which is always 0, and cleared up to the gouge tolerance too much.
   - *Chosen, turn:* the swing that `midpose` proves for each interval bounds each pose in it. The first version read the two end poses of the interval.
   - *Chosen, a turn that a machine can make either way round* (a half turn or more in B, or about X between two Y walls; the test of #9729): the cut clears the tool at its two ends alone. For a rapid the law reads the two ways, because more places are safer there. For a cut more places hide metal, and only one of the ways was cut.
   - *Chosen, cutter:* a context without a cutter, a cutter that does not agree with the tool geometry, and a drawn outline clear nothing. The shape that stands in for them is larger than the real cutter. The application states the real cutter for each operation.
   - *Dropped:* the exact swept volume of an arc or of a turn. No closed form is simple, and the loss is small and on the safe side: one or two gouge tolerances on an arc, and up to 0.25 mm at the end of the flutes in the middle of a step of a turn.
5. **The cost of a point:**
   - *Chosen:* a point stops when its band is covered. Each cut is first read at three places, which gives a span inside the exact one, because the volume that a convex tool sweeps on a line is convex. Only a point that is still open reads the exact spans. The newest cuts come first, a box in Z drops the cuts that can not help, and each corner of the lattice is read one time, under the highest of its four cells.
   - *Reading:* 12,000 turning feeds of 1 mm on 60 x 60 mm, stepover 0.3 mm, optimized build: 0.22 ms for one point, and 0.035 ms at a held lean. The pre-read had 20.9 ms and 4.9 ms for that size of path, on a different host.
   - *Dropped:* a limit in seconds or in points after which the rapid is named. It would refuse a good program for its length.
6. **The overhang is read over the whole band at the low rim** (the review of PR #9812, https://github.com/NeoTech/Camcraft/pull/9812#discussion_r5086247725):
   - *Chosen:* the height for `part_over` is its own argument of `struck`. The low rim gives the top of its whole band, as before this change, and a point of the lattice gives the top of the bands on its line, also as before. The exact span at the rim is for the leaning cuts alone. The first version used that span for the two. The line through the corner leaves the band long before the top of the band, so a flange of the part between the two heights hid a strike in raw stock.
   - *Dropped:* one height for the two readings. The leaning cuts need the heights that the band has on the line, and the overhang needs the top of the band.
7. **A leaning cut is in the cells along it, not in each cell of its box** (the second review of PR #9812, https://github.com/NeoTech/Camcraft/pull/9812#discussion_r5087037945):
   - *Chosen:* for each row of cells, the index takes the X range that the outline of the cut has there, grown by its radius. The range is never too small. A cell that is left out by mistake makes a cut clear less, never more.
   - *Reading:* 1,500 lines of 300 mm at 45 degrees with a ball of radius 1 and 20 mm flutes: 1.7 million entries. The box gives 34.7 million (the measurement of the review). 10,000 such lines: 11.6 million entries (93 MB). The verdicts on 1,500 random rapids after leaning cuts are the same with the two indexes.
   - *Dropped:* a long cut in short parts for the index. It gives more pieces for each point to read.
8. **A leaning cut takes a finding of `main` away only where the half cell round a line is cut too** (the rule of https://github.com/NeoTech/Camcraft/pull/9812#issuecomment-8194976072, for the findings https://github.com/NeoTech/Camcraft/pull/9812#discussion_r5088660085 and https://github.com/NeoTech/Camcraft/pull/9812#discussion_r5089489167):
   - *Why:* a line of the lattice stands for the metal round it, up to half a cell away. A leaning cut that covers the line says nothing of a thin wall beside it. A wall of 0.05 mm between two leaning slots, and the side of a slot that a shank a little wider than the cutter rubs on, were read as air.
   - *Chosen:* the reading of the choices 1 to 7 names a rapid as before. When it names nothing, the law asks what it says with each cut as an upright disc, which is the reading of `main`. If that names the rapid, the rapid is clear only when a second reading proves it (`rapid_stack_lean_sure.rs`). There each flute is smaller by half a cell, at its side and at its two ends, and each band is larger by half a cell. The bands are the exact sweep of a held rapid. In a turn they also grow by half the travel between two poses. The upright cuts of the path are smaller by half a cell too, and raw stock under an overhang is stock. Else the rapid stays named.
   - *What it costs:* a shank or a holder that is as wide as the cutter, in its own slot, is not proved clear, because the half cell at its edge goes past the wall of the slot. It gets the answer of `main`. A band that is narrower than what was cut by about one cell on each side is still freed.
   - *Dropped:* the two widest lines of each band as more lines to read (the first proposal). It names 3,167 of 3,227 strikes, not all, and it does not see a wall inside the band.
   - *Dropped:* a finer lattice. A thinner wall goes through each lattice.

## What `main` names stays named

| Law | Against `main` |
|---|---|
| (d7), no leaning cut before the rapid | The same verdict. 3,000 random rapids (holder, lean, place, part, upright cuts, grid of the program ahead): 2,593 named and 407 clear on the two, no difference |
| (d7), a leaning cut before the rapid | Stricter over the tool, which is #9769. A rapid that `main` names is clear only where the leaning cuts took the metal at each line of the lattice and in the half cell round it (choice 8). 10,000 random rapids after leaning cuts (slots, thin walls between two slots, overlapping rows, turning rapids), each clear one tested against the exact sweep of the cuts at sample points of the shank and the holder: `main` names 8,458. Of these 963 are clear here, and none of them has metal more than 0.02 mm deep in the tool. Without choice 8, 1,799 were clear and 95 of them had such metal. 31 rapids that `main` does not name are named here; `main` calls 30 rapids with such metal clear, and this law none |
| Each other law | No change: `Rest` is not changed, and `tilt_band::line_meets` gives the same values |

## Not covered

The law reads the turn between two poses on the letters A and B, as each law of `midpose` does. A machine that turns on other letters can take a different way between them.

## Check

The tests of #9769 are in `camcraft-app` (`drill_prior::leaning_link_9056`) and in `camcraft-sim` (`verify::rapid_stack_lean::tests_9769`, `verify::rapid_stack_lean_cuts::tests`). Those of choice 4 compare what a cut clears with the real tool at 4,001 places of the real move. Those of choice 5 count the readings, so they do not depend on the host. The PR has the record of each run and of each mutation.
