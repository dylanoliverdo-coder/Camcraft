## #4604 - Host-deterministic wrapped A-axis toolpaths and post tool angles

**What was decided.**
1. In `crates/motion/src/finishing3d/scan.rs` (`push_shallow_edge_supports`), replace platform `libm` calls (`asin`, `sin_cos`, `cos`, `tan`, `hypot`) with pure IEEE-754 arithmetic: 4-halving `det_asin`, 4-doubling `det_sin_cos`, `(1.0 - s * s).max(0.0).sqrt()`, and `(dx * dx + dy * dy).sqrt()`, keeping the `for k in 0..=steps` loop and `if t <= 0.0 || t >= 1.0` interior guard under the `M4.2b` bit-determinism invariant.
2. In `assets/posts/tormach.cps` and `assets/posts/haas.cps` (`toolAngle(a0, b0, c0)`), bypass `Math.sin` / `Math.cos` / `Math.atan2` when `Math.abs(b0) <= 1e-9` (direct `a0 - 360 * Math.round(a0 / 360)`) or `Math.abs(Math.abs(b0) - 180) <= 1e-9` (`180 - a0` normalized to `(-180, 180]`), falling back to the trig projection only when `b0` tilts off `0` and `180`.
3. Regenerate the fixtures previously sensitive to platform `libm` rounding: `examples/catalog/multiaxis/wrapped/`, `crates/app/tests/goldens/wrap_rotary_parallel_microarc4.nc`, and `examples/first-continuous-4axis-part.{camproj,nc}`, and synchronize the derived guide charts and NC excerpts (`site/static/guide-pictures/first-continuous-4axis-{a-count,paths}.svg`, `site/content/guide/getting-started/first-continuous-4axis-part.md`, `site/tests/test_first_continuous_4axis_part.py`).

**Why.**
- `examples/catalog/multiaxis/wrapped` previously diverged between Linux x86_64 (`glibc` `libm`) and macOS arm64 (`libSystem` `libm`) in two places, plus one downstream cache digest:
  - In `push_shallow_edge_supports`, evaluating `t` at `k = 0` (`theta_lo`), `k = steps` (`theta_hi`), and interior angles via platform `libm` `sin(asin((cz - z) / r))` flipped `t` by 1 ULP across hosts (`t = +2.05e-15` on macOS vs `<= 0.0` on Linux for the groove-wall facet at `cz = 3.7429503456318045`), shifting the convex-hull intersection `(0.778468, 11.050566)` vs `(0.779934, 11.051441)` across four groove segments (`28` moves in `Wrap finish`), which also changed `Groove rings`'s upstream `prior_digest` stamp.
  - In `tormach.cps::toolAngle`, passing exact 4-axis records (`B == 0` or `B == +-180`, quantized to `0.001` deg in `cnc::serialize`) through `Math.atan2(Math.sin(...), Math.cos(...))` injected `~1e-13` deg of platform `libm` noise, flipping exact `.0005` turning midpoints (`b1 = a0 + (a1 - a0) * 0.5`) across hosts (`75` A-word `.0005` ties and `56` downstream `G93 F` lines in `wrapped.nc`, including opposite roundings on forward vs reverse passes of the same `488.859 <-> 493.302` move on Linux itself).
- Using only IEEE-754 `+`, `-`, `*`, `/`, and `sqrt` (`det_asin`, `det_sin_cos`, `toolAngle` fast-path) makes both shallow-edge tangency selection and 4-axis post output bit-identical across hosts without adding any crate dependency.

**Considered and dropped.**
- *Restricting `push_shallow_edge_supports` to `1..steps` (skipping `k = 0` and `k = steps`):* drops tangent samples near `|sin(theta)| = 1` needed by `rotary_coverage` at `seam 180` (`12.8 deg` gap) and shifts `first-continuous-4axis-part`.
- *Unconditionally accepting `t` at `0` / `1` (`t.clamp(0.0, 1.0)`):* breaks `rotary_coverage` at `seam 0` (`12.1 deg` gap).
- *Table-based 1-ULP `det_asin` / `det_sin_cos` (`0..=steps`):* alters the `k = 0`/`steps` `+-1 ULP` crossing sign relative to existing `rotary_coverage` coverage (`seam 180`), `microarc_test_part`, and `continuous_4axis_part`, whereas 4-halving `det_asin` + 4-doubling `det_sin_cos` preserves `rotary_coverage` (`4/4`), `finishing3d` (`126/0/1`), `multiaxis` (`157/0/3`), and symmetric `Groove rings` output while removing all platform `libm` calls.
- *Adding a software `libm` dependency across workspace crates:* blocked on maintainer approval (`Cargo.toml` dependency rule) and unnecessary once `scan.rs` uses pure IEEE-754 arithmetic and `toolAngle` avoids trig for `B = 0 / +-180`.
- *Replacing `tormach.cps`'s incremental `var to = aSection + d` with `haas.cps`'s `a + 360 * Math.round(...)`:* avoided to keep existing non-wrapped Tormach goldens untouched.

**Cost to change later.**
Local to `push_shallow_edge_supports` in `scan.rs` (`det_asin`, `det_sin_cos`), `toolAngle` in `tormach.cps` and `haas.cps`, and the `4604` pinning tests in `rings_tests.rs` and `tool_angle_exact.rs`.
