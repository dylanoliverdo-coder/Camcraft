## #1870 - PlasmaProfile through-cut on DXF sketches with per-chain overrides

- **What was decided**:
  1. Reuse `contour_sketch_pick::collect_chains` and `ChainOverride` for `OpParams::PlasmaProfile`, adding `chain_overrides: Vec<ChainOverride>` directly to `PlasmaOp` and `PlasmaDto` (omitted from serialization and digest stamping when empty so non-sketch plasma operations preserve existing stamps and project files).
  2. Enforce plasma centerline-only open-chain safety across both validation layers: `contour_chain_rows` refuses `Left`/`Right` and `Inside`/`Outside` on open chains for `PlasmaProfile`, and `plasma_sketch::validate_plan` refuses `PlasmaComp::Control` (`G41`/`G42`) when any open chain is present. Per-chain `reverse` flips open runs cleanly and feeds `ContourOverride` into `motion::plasma::plasma_profile_with_overrides`.
  3. Permit standalone `Inner` cuts (`parent: None`) in `sim::verify::plasma::shape::well_formed` and construct per-contour role-aware material regions in `motion::plasma::roles::build_forbidden` when `part_solid = false` and explicit overrides differ from natural nesting parity, preserving the single `part_by_nesting` region path when natural parity holds.

- **Why**: Sharing `ChainOverride`, `SketchChain`/`SketchLayer`, and `collect_chains` keeps UI/MCP/DTO behavior aligned with `2D Contour`, avoids inventing a parallel override type, keeps existing plasma digests stable, and ensures standalone hole or forced-side DXF picks are kerf-verified against the surviving plate rather than false-positiving on nesting parity.

- **What was considered and dropped**:
  - Mapping DXF sketch chains only inside `selection.rs::selection_geometry_impl`: dropped because `Contour` and sibling sketch ops already resolve through dedicated `*_sketch.rs` modules where `ChainOverride`, chord approximation error tracking, and summary notes live.
  - Leaving `Inner` without `parent` malformed in `sim::verify::plasma`: dropped because picking a single `holes` layer or `SketchChain` hole from a DXF produces legitimate parentless inner holes whose surrounding enclosure check (`found != c.parent`) already rejects mismatched nesting.

- **Cost to change later**: Confined to `crates/app/src/operation/plasma_sketch.rs`, `crates/motion/src/plasma/roles.rs`, `crates/app/src/project/plasma_dto.rs`, and one check removal in `crates/sim/src/verify/plasma/shape.rs`.
