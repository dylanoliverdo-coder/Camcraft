## #6482 - Check the XY stock footprint before refusing a non-centre-cutting dive as solid

**What was decided:** Pass the known XY stock footprint into `machining2d::Motion` (`stock_footprint: Option<Region>`) and check `plunge_law::Solid::under` before refusing a non-centre-cutting axial descent or second dive as a plunge into solid. Populate `StartSide.stock` in `pass_start_stock::pocket` for all `PassStart` modes (`Auto`, `Inside`, `Outside`), and pass it to `pocket_avoid_entered_started_on` in `crates/app/src/operation/generate.rs`. When `stock_footprint` is `None` or empty, or when `xy` is non-finite, `Motion::over_stock` returns `true` so unknown stock stays solid.

**Why:** When a 2D Pocket or 2D Adaptive operation starts at `Outside`, an entry or second dive whose full tool disc sits outside the stock outline in XY plunges through air, not into solid material. Previously `pass_start_stock::pocket` populated `StartSide.stock` only for `PassStart::Auto`, `pocket_avoid_entered_started` took only `PassStart`, and `machining2d` descent and second-dive checks treated every axial plunge as over solid.

**Considered and dropped:**
- Checking only the tool axis (`region.contains(xy)`) instead of the full tool disc: dropped because a plunge whose axis is just outside the stock can still catch the stock edge with its cutting rim. `plunge_law::Solid::under` tests the full tool disc (`disc_overlaps`).
- Exempting `PassStart::Outside` from `plunge_law::guard`: dropped because interior pass restarts and second dives over stock still require a centre-cutting tool or a ramp/helix entry.
- Changing the signature of `pocket_avoid_entered_started`: kept `pocket_avoid_entered_started` as a forwarding wrapper to `pocket_avoid_entered_started_on` so existing callers need no signature update.

**Cost to change later:** Confined to `pass_start_stock::pocket`, `generate.rs`, `pocket_avoid_entered_started_on`, `pocket_emit`, `Motion`, `descent`, `descent_dive`, `ladder_links`, and `entry_warn`. No schema or public parameter changes.
