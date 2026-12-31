## #8729 - A stair of level and straight feeds is one steep run

**Decided:** A separate `StairRun` (`crates/sim/src/verify/nc_stair.rs`) beside `PlungeChain`'s straight and steep-feed state tracks tiny descending feeds (`down <= tol`) and level treads (`down == 0.0`) whose sum stays steeper than `RAMP_LIMIT_DEG` and is not straight. It reads the stock surface with zero tolerance slack before any straight-hole flush cuts earlier micron steps away, and names `Warning::PlungeNotJudged` only on a descending move (`from.z > to.z`) when no finding was already emitted for that move. Keeping `StairRun` beside `steep_*` means a level tread never changes `steep_named`, `steep_surface`, or `tiny_steep`, and never drops a finding that `main` gives.

**Why:** 1400 feeds by turns, Z -0.009 then X +0.012, go 6.3 mm down at about 37 degrees into solid stock. Each level tread ended the steep run, so the check named nothing. Folding treads directly into `steep_*` broke `main` when a level cut separated two steep feeds or a steep feed and a straight plunge, and micron-step stairs (`1-3 um`) had their initial surface cut away by `PlungeChain::read` before `steep_surface` recorded it.

**Dropped:**
- Modifying `PlungeChain`'s `steep_*` run in place: a level tread keeps `steep_named` and `tiny_steep` alive and hides later steep feeds and `CenterCutPlunge` / `Plunge` findings.
- Starting the sum again at each step with no lateral travel (`#8576`).

**Not covered:**
- `camcraft-sim check` (`crates/simview/src/check/entry_feed.rs`) still reads each move alone (`PlungeChain::steep_feed`); `Steep::SCOPE` now states that a stair of level and straight feeds under `0.01 mm` stays silent there.
- An arc tread (`m.arc.is_some()`), a rapid tread (`MoveKind::Rapid`), a tread that rises (`down < 0.0`), a zero-length move (`lat == 0.0`), and a tread with floating-point Z noise (`m.from.z - m.to.z != 0.0`) end the stair run.

**Cost / Change later:** six fields in `StairRun` (`nc_stair.rs`) alongside `PlungeChain`. Zero new fields on `PlungeChain`'s existing steep state.
