## #6128 - Built-in vise fit accepts quarter turns about Z instead of auto-rotating

**What was decided.** Fitting a built-in vise to the setup's stock accepts a
quarter turn about +Z (`0`, `90`, `180`, or `270` degrees). Negative or
wrapped multiples of 90 degrees (such as `-90` or `360`) normalize modulo 360
to the matching quarter turn. Non-quarter and non-finite angles are refused
by name. At `0` degrees, fit does not auto-rotate when the stock is too wide
across Y; if turning by 90 degrees would fit, the refusal message names that
turn. In the GUI, **Turn about Z (yaw)** stays visible while **Fit to the
stock** is ticked, and the fit preview updates its clamped axis and fixed-jaw
side. In MCP, `add_builtin_vise` adds `turn_deg` (default `0`), refused when
`fit_to_stock` is not true.

**Why.** Existing scripts, tests, and user setups expect `0` degrees to clamp
across Y with the fixed jaw on `+Y`. Auto-rotating at `0` degrees would
silently change default placement. Accepting all four quarter turns lets the
user pick both the clamped axis (`X` or `Y`) and the fixed-jaw side (`+Y`,
`-X`, `-Y`, or `+X`) for standard and self-centering vises, while preserving
exact axis-aligned stock bounds and collision geometry.

**Dropped.** Auto-rotating at `0` degrees when the Y width exceeds
`max_opening`. A separate axis-only dropdown that could not choose between
`+Y`/`-Y` or `+X`/`-X` for the fixed jaw. Allowing arbitrary non-quarter
angles during fit, which would leave the vise jaws out of square with an
axis-aligned stock box.

**Cost to change.** Low. Quarter-turn normalization and frame rotation live in
`crates/app/src/vise.rs` (`quarter_turn`, `fit_to_stock_turned`). Adding
quick-pick buttons or an auto-turn option later needs no file-format change.
