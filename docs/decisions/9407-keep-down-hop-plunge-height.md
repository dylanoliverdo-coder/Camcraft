## #9407 - 3D ladder keep-down hop rapid stops at plunge height over the floor

**What was decided.**
- When `LevelCtx::traverse` runs with `lvl.kept == true` and the tool moves in XY (hopping via `lvl.hop_z`), its downward rapid stops at `(tz + plunge_height).min(lvl.hop_z.max(tz))`, where `tz = standing(b, lvl, &[to], 0.0, lvl.tz)` is the floor there (never below the retract/hop plane when `hop_z < tz + plunge_height`).
- `traverse` returns `bool` (`true` when it hopped). Callers that follow `traverse` (`rapid_to_descent` used by `try_push_arc`, `push_helix`, `push_zig_at`, `push_diag_ramp_at`, and `substituted_dive` when no dive spot fits) feed vertically (`MoveKind::Plunge`) from `b.at().z` to the descent start height instead of rapiding to `lvl.tz` (`prev_z`) or `z0`.
- `try_push_arc` routes `lvl.kept && (leg.x != l.start.x || leg.y != l.start.y)` through `traverse` + `rapid_to_descent` + `push_vertical_arc`, rather than `push_arc_lead(..., z0)`, so the post-hop descent plunges from the rapid-margin height to `z0` (`prev_z`) before the arc fan.
- Stored-path stamps for `OpParams::Pocket3D`, `OpParams::MultiAxisRough`, and `OpParams::RotaryOffset` with `links.level == Link::KeepDown` are salted in `stamp_9407.rs` so cached paths saved before this fix read `OpStatus::Stale` once.

**Why.**
- `Link::KeepDown` sets `lvl.tz = prev_z` and `lvl.kept = true` after feeding at `prev_z` to `descent::start`. When the actual descent starts at a different XY (for example, an `Arc` that did not fit at `prev_z + plunge_height` before `KeepDown` capped `from()` at `prev_z`, or a helix/zig/dive fallback), `traverse` hops up to `lvl.hop_z` and must treat the return rapid like any retract hop rather than rapiding down to `prev_z` with 0 mm clearance.

**What was considered and dropped.**
- Changing `descent::start` to compute `from()` as if `KeepDown` had already succeeded: rejected because `KeepDown` can still fail its chord/stay-down proof and lift to `hop_z`, and even when `KeepDown` succeeds, `find_clear_helix`, `zig_fallback`, and `substituted_dive` can still hop to a different XY and still require `traverse` and its callers to stop at `plunge_height` over the floor.
- Making `traverse` itself emit `MoveKind::Plunge` down to `tz`: rejected because `feed_down` and `plunge_from_top` run `plunge_law::guard` before feeding, and `rapid_to_descent` / `push_arc_lead` also decide whether to lift or feed to `z0`.

**Cost to change later.**
- Localized to `LevelCtx::traverse`, `descent_retry::rapid_to_descent` / `try_push_arc` / `push_zig_at` / `push_diag_ramp_at`, `descent::push_helix`, `substituted_dive`, and the scoped salt `stamp_9407`.
