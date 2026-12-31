## #9907 - Lift short-drill bore veto only when flat end mill moves sweep the bore

**What was decided.**
In `crates/app/src/operation/bore_ahead.rs` (`open_to`), a narrow starter drill ahead still overrides a stock grid that reads open (#7454), unless flat end mill operations ahead (`MillsAhead` in `crates/app/src/rest/pilots.rs`) prove directly from their cut moves that the entire bore disc out to `r - BORE_MARGIN` (outside the drilled radius) was swept at `z <= low + Z_SLACK`.
Coverage is tested on a `0.1 mm` XY lattice where every point must lie inside a flat end mill's sweep by `0.1 / sqrt(2) mm` (`~0.0707 mm < BORE_MARGIN`), excluding rapids, tilted or rotary moves, non-XY arcs, non-finite coordinates, non-flat tools, and WCS-yaw setups.
Pattern folders (#9212) evaluate each copy against its own placed mills without inflating mill radius by copy rounding.
`deep_start_note.rs` stays conservative (`MillsAhead::none()`).

**Why.**
Reading the coarse stock grid alone would reintroduce the #7454 stock-size dependence (a 400 mm stock cell falsely reading open).
Sampling the exact swept disc of upright flat end mill moves keeps the check independent of stock size while permitting the normal drill-then-mill-then-tap workflow.

**Considered and dropped.**
- Crediting non-flat cutters (ball nose, bull nose with corner radius, taper): dropped because corner fillets and tips can leave material at the bore floor; strict refusal is safer.
- Transforming mill moves under WCS yaw: dropped to keep the change small and safe; yawed setups keep the strict refusal until a dedicated WCS-yaw transform path is needed.

**Cost to change later.**
Low: confined to `bore_ahead.rs` and `rest/pilots.rs` (`MillsAhead`).
