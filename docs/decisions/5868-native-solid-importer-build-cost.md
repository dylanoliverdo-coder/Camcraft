## #5868 - Native solid importer build cost in `camcraft-geometry`

Date: 2026-12-15

**Decided:** Keep the current `camcraft-geometry` -> `camcraft-kernel` native dependency on `main` for now, while noting that a cold build of `camcraft-kernel` + `solidcore-*` accounts for ~94% of a fresh `camcraft-geometry` build (~322–372 s vs ~18 s without the kernel).

### Measurements

1. **Windows x86_64** (`rustc 1.100.0 (0ef1bc386 2026-11-09)`, `-j 4`, `CAMCRAFT_NO_SCCACHE=1`, commit `3f1e7d502`, empty `CARGO_TARGET_DIR` for cold):
   - `cargo test -j 4 -p camcraft-geometry --lib geo2d` (cold, build + run): ~372 s (40 passed, 0 failed)
   - `cargo test -j 4 -p camcraft-geometry --lib geo2d` (warm, no edit, build + run): 0.89 s (40 passed, 0 failed)
   - `cargo test -j 4 -p camcraft-gcode --lib` (warm `camcraft-geometry`, cold `cl` + `gcode`, build + run): 8.63 s (4 passed, 0 failed)

2. **Linux x86_64 comparison** (AMD EPYC 9534, `rustc 1.100.1`, `-j 4`, `CAMCRAFT_NO_SCCACHE=1`, commit `8682cb7ef`, empty `CARGO_TARGET_DIR` for cold; no-kernel gates `target_arch = "wasm32"` code path via `camcraft_nokernel`):
   - `cargo test -p camcraft-geometry --lib geo2d --no-run` (cold): 322.61 s with kernel (93 normal deps) vs 17.84 s without kernel (31 normal deps; ~18x faster).
   - `cargo test -p camcraft-geometry --lib geo2d --no-run` (after `touch crates/geometry/src/lib.rs`): 1.81 s with kernel vs 1.22 s without kernel.
   - `cargo test -p camcraft-gcode --lib --no-run` (warm `geometry`): 6.69 s with kernel vs 6.37 s without kernel (319.48 s cold with kernel).
   - STEP control: native STEP import (`camcraft-kernel::solidcore_step` / `step_agreement`) requires `camcraft-kernel` + `solidcore-*`; `wasm32` / browser builds already exclude `camcraft-kernel` via `target_arch = "wasm32"` in `crates/geometry/Cargo.toml`.

### Affected Callers (`cargo tree -i camcraft-kernel -e normal --depth 1`)

- Direct caller: `camcraft-geometry` (sole normal dependent of `camcraft-kernel`).
- Downstream planar/CL/G-code consumers: `camcraft-cl`, `camcraft-gcode`, `camcraft-tools`, `camcraft-motion`, `camcraft-sim`, `camcraft-post`, `camcraft-app`, `camcraft-ui` all reach `camcraft-kernel` transitively through `camcraft-geometry`.

**Why:** Warm incremental builds (`0.89 s`–`1.81 s` for `geo2d`, `6.69 s`–`8.63 s` for `gcode`) and `wasm32` browser builds (which already gate out `camcraft-kernel`) are unaffected, and `sccache` / shared `target/` amortizes the cold `solidcore-*` build on CI and developer hosts. Extracting an optional-reader feature or adapter crate is deferred until cold-build isolation for `cl`/`gcode`-only crates becomes a bottleneck.

**Considered and dropped:**
- Splitting `camcraft-kernel` behind a Cargo feature flag or separate `camcraft-solid-import` crate now: saves ~305 s on empty-target `geo2d`/`gcode` builds, at the cost of feature-matrix and adapter migration across `camcraft-geometry`, `camcraft-app`, and native STEP tests.

**Cost to change later:** Medium — `camcraft-geometry` is the sole direct dependent of `camcraft-kernel`, and `wasm32` already defines the no-kernel boundary, so gating native STEP behind a feature or moving the importer to an adapter crate is localized.
