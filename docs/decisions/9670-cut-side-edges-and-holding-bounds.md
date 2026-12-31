## #9670 - Cut-side bounds on steep flanks, crossing ribs, fine cusps, non-quarter turns, and `Body::holding_bounds`

- **What was decided**:
  1. The slope of each gap (`side_search::Side::steep_in`, `side_cross::cut_steep`): 4:1 (`STEEP`) applies where the cuts of the gap stay within it. A cone gives its own `cot`, a leaning cone at least 16 and at most 64, a leaning flat tool at most 64, and a round corner or a ball the slope at the height that the cuts leave, at most 32. Each part has a job that is red without it.
  2. Upright walls: `carry_cut::flanks` leaves out only straight cuts along an axis, and `carry_cut::walls` gives each direction of a leaning frame. `side_search::at_walls` also reads the middle of each two walls that are closer than a cell.
  3. Thin metal between two walls (`side_feature`): the walls of the cuts of one direction are compared cell by cell, in their own frame. A cell that a cut covers is done at once, so the passes of a finish give nothing and do not use up the search. A crossing with metal beside it gives a line of metal, under the air of its cuts and cut by the cuts of all other directions. `side_reach` reads at these lines. A turn that is no quarter turn puts them into its columns (`fold_tilted_features`) before the exact record is dropped, but only where the covering read of #9351 does not hold them already.
  4. The limit of that search (20 million pairs of walls for one direction) is on the safe side. In a cell that is not searched, all that the cuts can leave counts as metal. So does a line that cannot be read. The box of `holding_bounds` is for sizes: it does not take such metal in, and a warning in the log says that it can be short.
  5. `Body::holding_bounds` takes X and Y from the search of the sides, and Z from `carry_bounds_z::widen_z`, where the exact record is kept. There the limit of a helix is the height at its nearest place, not at its lower end. The result of each side's search stays with the record (`ReachCache::side`): the box of the laws and the box of the stock share one search. A cut clears it.
  6. Two salts, so that a path from before reads Stale one time and does not post: `carried-cut-side-9670` (`rest::cut_side`, the scope of #9365) and `tilted-carry-thin-metal-9670` (`stamp_9351`, a stock through a turn that is no quarter turn). The refusal of a Face below the stock needs none: a longer box refuses less.

- **Why**:
  A fixed grid of reads always misses a narrower tooth. The slopes and the crossings come from the cuts, so only the places that need a closer ray get one. A search that ends with no word let the post of case 4 through beside a ball finish of 50 passes.

- **What stays refused, on the safe side**:
  After a turn that is no quarter turn, a rapid near thin metal is refused further out than 0.05 mm. For the thin post at Z 30, hops with 0.05 to 3 mm of clearance are refused, and 6 mm posts. For the tooth at X 75, 1.5 mm posts. The reason is the covering read of #9351: each column holds its block of 5 by 5 columns. A thick boss is refused at the same distances on `main` too. At a quarter turn, 0.05 mm of clearance posts.

- **Known limits**:
  - Two walls that are closer than a cell, not parallel, and with no crossing near them get no line of metal. After a quarter turn the reads and the slopes still hold for them; after another turn only the columns do.
  - The search in Z ends after 50,000 steps, with a warning in the log.
  - A body that is made again from the program gets a new search of its sides: `setup_stock::incoming` and the setup sheet make one for each call. On a ball finish of 20,200 short sloped moves, that first search takes 17.6 s at X 90 and 1.6 s at X 180 in a release build. The next reads of the same body take 0.0 s and 0.2 s. A record of sides that outlives its body would remove this; it is not in this change.

- **Considered and dropped**:
  - More reads everywhere (`PLACES`, or a finer 5 by 5 grid): misses what is narrower than the step, and multiplies the work on smooth passes.
  - Keeping the exact record through a turn that is no quarter turn: against the contract of the column hull (`carry_tilt`).
  - Counting only the pairs that can make metal, with the old limit: the order of the cuts would still decide what is lost.

- **Cost to change later**:
  Local to `crates/sim/src/stock_sim/` (`side_feature.rs`, `side_cross.rs`, `side_cross_geom.rs`, `side_search.rs`, `side_reach.rs`, `side_cap.rs`, `cut_reach_index.rs`, `carry_bounds.rs`, `carry_bounds_z.rs`, `carry_cover.rs`, `carry_cut.rs`) and the two salts in `crates/app/src`. No public API changes. A salt that is out cannot be taken back without one more Stale read.
