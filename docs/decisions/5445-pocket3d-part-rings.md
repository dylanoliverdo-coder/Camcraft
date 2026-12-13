## #5445 - Grow 3D Pocket Offset rings around the part and trim excess outside stock reach

**What was decided:**
- Pass the level `band` alongside `plan_stock` (`stock`) into `machining3d::hsm::plan_level` and `level_side::start_side`. Set `around_part: !rest && !shell && !on_wrap && band.is_some() && start != PassStart::Auto`, while `start_side`'s `stock` field, `hsm::air_start`, and `level_side::ring_level` keep reading `plan_stock` (`stock`) so center-cutting tools do not falsely mark the outer `0.01 mm` open-side edge as in air or trigger `AIR_ENTRY` notes when `plan_stock` is `None`.
- Add `machining2d::ring_side::sides_exact` for zero-offset `from_holes` levels (`off == 0.0`, where `c == part` and `holes = filled.difference(&part)`): split `c` directly into whole `WALL` (CCW) and level `0` (CW) closed loops without `SIDE_EPS` (`4 * ARC_TOL`) offsetting.
- Add `machining2d::ring_side::{stock_reach, reach_check_area, trim_outside_stock}` for `around_part` plans whose `c` extends past `stock.offset(tool_r + 2.0 * ARC_TOL)`. When `c` reaches outside that envelope, trim rings and open pieces in `out[first..]` to `stock_reach` before `share_ends` / `edge_route`, and check `unswept` against `reach_check_area`.
- Move the block and lug fixtures of `crates/app/tests/pocket3d_air_band.rs`, with their two tests, to the module `pocket3d_air_band/open_side.rs` of the same test target, because the file grew to 467 lines (**400-line files**). No assertion changed in the move.
- Update `crates/app/tests/pocket3d_air_band/open_side.rs::a_face_mill_restarts_each_pass_from_its_open_side`: assert that a single central block (`world_with_block`) keeps its rings whole (`restarts == 0`), and exercise parted-ring restarts (`restarts > 0`, axial descents on air or cut floor, `warns.is_empty()`) on `world_with_two_blocks`. (`OPEN_SIDE_ENTRY` remains pinned in `machining3d::reentry::tests::a_non_centre_cutting_restart_enters_from_its_open_side`.)
- Update `crates/app/tests/remachining/skin_lift.rs::a_low_retract_plane_leaves_the_lifts_for_verify_to_convict_by_name` to cut two levels (`stepdown = 0.5`) with `Link::Retract`, because single-level Offset rings now wrap continuously around the centered tower (`around_part: true`) with no mid-level split lifts beside the skin.

**Why:**
1. `level_side::start_side` previously checked `stock.is_some()` on `plan_stock`, which is `None` for center-cutting tools and in many 3D roughing calls, so `around_part` stayed `false` and `OffsetRings` / `Waterline` eroded inward from the stock outline and sliced every ring on raised bosses into separate pieces.
2. When `off == 0.0` (3D level), `sides(&c, &hc.offset(SIDE_EPS)?, ...)` with `SIDE_EPS = 0.020` split hairline `wall_reach` corridors (`0.020 mm`) into dozens of alternating `0` and `WALL` fragments, adding unnecessary retracts.
3. Because `around_part` grows holes outward over a `band` wider than the stock, rings outside `stock` caused crossing chords at corners when linked unless rings whose disc never reaches the stock were trimmed back before joining. Keeping `2 * ARC_TOL` on `stock_reach` preserves the skin `pocket_hsm::in_air` (`AIR_ENTRY_GAP = 0.005`) needs for non-center-cutting air entries.

**Considered and dropped:**
- Passing `band` into `plan_level` or `StartSide::stock` when `plan_stock` is `None`: dropped because center-cutting tools would falsely treat `0.01 mm` inside stock as air and suppress `PASS_START_NOTE` / `AIR_ENTRY` invariants.
- Trimming `stock_reach` to `stock.offset(tool_r)` without `2 * ARC_TOL`: dropped because `pocket_hsm::in_air` needs the outer edge just outside `stock.offset(tool_r)` so `ring_lead` keeps its air-entry note and non-center-cutting plunge clearance.
- Filtering pieces only after `share_ends` / `edge_route`: dropped because out-of-stock closed loops and chords create cross-links at corners before trimming.

**Cost to change later:** Confined to `machining3d::{ladder, hsm, level_side}`, `machining2d::{level_rings, ring_side}`, and their tests (`ring_side_tests`, `pocket3d_around_part`, `pocket3d_air_band`). One `pub(crate)` signature (`hsm::plan_level`) adds `band: Option<&Region>`.
