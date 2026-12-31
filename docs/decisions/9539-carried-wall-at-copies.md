## #9539 - Lateral rapids at a copy read the carried stock and conical cutter tip

**What was decided.** `rapid_copies::judge` now passes Copy 1's actual carried solids (`carried.solids` / `solids`), rather than the uncarved outer bounding box `raw.solid`, as `first` to `past_the_first` (`DeclaredGaps::touched` via `crate::rest::gaps_touched`), `all_in_it`, and `feed_copies::judge`. In `camcraft_sim::verify::rapid_stack`, `rapid_hits(..., Reads::Whole)` evaluates the cutter band against `Cutter::judged(cx.tool, cx.cutter).lift_at(...)` at the minimum plan distance from each cell to the rapid trace.

**Why.** In #9539, Setup1 carried a stepped stock with a 28.0 mm land and a taller wall into Setup2. `raw.solid` gave an outer bounding box across the whole part, so `gaps_touched` and `covers` hid the shifted wall at later copies inside that box. Evaluating `Cutter::lift_at` at copies aligns `Reads::Whole` with `verify::rapids` and `#9455`: #9539's `118` degree `DR-0600` drill cone clears `Z30` geometrically at `d = 5.25 mm` and posts, while taller walls (`Z33.5`) or flat-ended tools (`180` degrees) are held. Sub-cell thin walls and ribs are already handled by `DeclaredGaps::touched` (#9369) and single-setup cuts clearing Copy 1 only by `PriorPlan::at_each_copy` (#9212).

**What was dropped.**

- Replacing `first` everywhere with `-inf` (checking full `solid` without `first`). That would trigger grid quantization and `model_excess` halos along edges where Copy 1 already stood cleanly beside `first`.
- Checking the cutter as a flat disc at copies (`lift_at = 0.0`). That falsely refused clear conical-drill hops over Z30 walls and conflicted with `#9455`.
- A separate `thin_gaps_onto` helper and `first_cut` subtraction in `rapid_copies`: `upstream/main` already solves sub-cell walls with `DeclaredGaps::touched` (#9369) and single-setup Copy 1 cuts with `PriorPlan::at_each_copy`.

**What it costs.** When a carried stock is stepped, `past_the_first` no longer short-circuits on `covers(raw.solid, ...)` and runs `gaps_touched` over the copy window, and `rapid_stack::meets` evaluates `min_dist_cell_to_seg` and `Cutter::lift_at` per reached cell when `Reads::Whole` checks the cutter band.

**To change it later.** Pass `raw.solid` as `first` in `crates/app/src/operation/rapid_copies.rs::judge` and drop the `conical` `Cutter::lift_at` check in `crates/sim/src/verify/rapid_stack.rs::meets`.
