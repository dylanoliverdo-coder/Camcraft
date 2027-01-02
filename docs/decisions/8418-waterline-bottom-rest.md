## #8418 - Skip the solid's flat bottom face in shaped Waterline rest verification

**Decided:** In `crates/sim/src/verify/shaped_rest.rs` (`judge`), skip downward-facing facets (`n.z < -1e-6`) whose three vertices all lie at the model's lowest Z (`model_bottom`, within `1e-6 mm`).

**Why:** On a closed solid with default `bottom_z`, the bottom face lies inside the sampled band `[z_lo, z_top + stepdown]`. Previously, the first downward sample on that bottom face returned `Warning::RestUnjudged` (`flat or bull-nose rest unmeasured from move 1`) for every Waterline finish with a flat or bull-nose cutter. Downward faces above `model_bottom` (real overhangs, undercuts, or downward chamfers) still return `RestUnjudged`.

**Dropped:**
- Skipping all downward samples with `n.z < -1e-6`: would hide real overhangs and undercuts above the bottom face.
- Checking `p.z <= model_bottom` inside the sample loop after sampling: skipping the flat bottom facet before sampling also avoids wasting `MAX_SAMPLES` budget on it.

**Cost / Change later:** Four lines in `crates/sim/src/verify/shaped_rest.rs`. No file format or parameter change.
