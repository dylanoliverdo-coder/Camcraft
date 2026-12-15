## #3902 - Allow `tip_angle = 180.0` for `ToolKind::Drill` (flat-bottom drills)

**Decided.** Keep `ToolKind::Drill` as the single drill kind and allow
`tip_angle == 180.0` (`60.0 < tip_angle <= 180.0`) for `ToolKind::Drill` only:

- `crates/tools/src/tool_sanity.rs`: allow `tip_angle <= 180.0` for
  `ToolKind::Drill` (refusing `> 180.0` by name); every other `ToolKind` keeps
  its strict `< 180.0` bound.
- `crates/tools/src/meridian.rs`: allow `0.0..=180.0` for `ToolKind::Drill` and
  treat `(tip_angle - 180.0).abs() <= 1e-9` explicitly as the square tip
  (required because `90.0_f64.to_radians().tan()` is finite `~1.63e16` in
  IEEE-754 `f64`).
- `crates/tools/src/tools.rs` (`Tool::profile`): draw the flat bottom rim
  `(0.0, r)` for a 180-degree drill instead of a degenerate `1e-16` cone point.
- `crates/sim/src/verify/probe.rs` (`Cutter::of` and `Cutter::atoms`): map a
  180-degree drill to a flat-ended `Prof::Flat(r)` cutter (`tip_height = 0.0`,
  `lift_at = 0.0`), matching `drilling::drill_point_length`, `stock_sim_plan`,
  and `nc_sim::tools`, all of which already handled `(tip_angle - 180.0).abs() <= 1e-9`
  as a flat-bottom drill.
- `crates/app/src/rest/ahead.rs` & `crates/app/src/rest/pilots.rs`: distinguish an
  explicit 180-degree flat-bottom drill (`flat_drill: true` -> `cone: None`) from
  an unstated point (`tip_angle == 0` -> 118-degree fallback), and include
  `flat_drill` in `digest_of`, so pre-drilled pocket entry and lathe axial pilots
  credit the flat floor without a discontinuity at `180.0`.

**Why.** `motion::drilling::drill_point_length`, `app::stock_sim_plan`, and
`app::nc_sim::tools` already implemented 180-degree flat-bottom drills with zero
point allowance and flat cylinder stock removal, but `tool_sanity` and
`meridian` rejected `tip_angle = 180.0` upfront, blocking `.camtools` import and
tool creation. Representing flat-bottom drills via `ToolKind::Drill` with
`tip_angle = 180.0` keeps the `.camtools` and `.camproj` file formats unchanged
(no version bump).

**Dropped.**

- Adding a separate `ToolKind::FlatBottomDrill` enum variant: unnecessary
  duplication across every `ToolKind` match, `.camtools` schema version bump,
  and divergence from `drilling::hole` / `stock_sim_plan` / `nc_sim` which
  already key off `ToolKind::Drill` + `tip_angle == 180.0`.

**Cost to change later.** Low. All seven layers (`tool_sanity`, `meridian`,
`tools::profile`, `verify::probe`, `drilling`, `stock_sim_plan`/`nc_sim`, and
`rest::ahead`/`rest::pilots`) share the same `(tip_angle - 180.0).abs() <= 1e-9`
predicate on `ToolKind::Drill` with zero save-format migration.
