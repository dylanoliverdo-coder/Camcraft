## #9161 - Rings bore: credit own earlier cuts and match the post gate's sure prior read

Date: 2026-12-26

**Decided:** Before `LevelStock::bore` raises a rings bore's first entry over stock standing above a hole's mouth, `over_mouth` credits cuts already made by earlier moves of the same bore (`own_surface_before`), and reads the program ahead on the sure prior grid (`PriorCell::sure` and `verify::prior_surface(..., tool_r)`), matching `prior_reread::acquit_dives` (#6260, #7236).

- `bore_carry::over_mouth` inspects each hole's own move range (`bore_started_ranges`) against the cutting chords (`extract_cuts`) of moves strictly before each vertical rapid down.
- `own_surface_before` evaluates the full tool footprint disc (`foot_r = (tool_r - chord_tol).max(0.0)`, 8 rings / 16 rim samples) and pre-filters earlier cuts by XY bounding box before segment-distance checks. Sloped moves credit their shallower Z across the XY span and their deeper Z only over the deeper endpoint disc, matching `verify::rest::move_cuts`.
- `over_mouth` reads `PriorCell::sure()` (not `PriorCell::get()`), so it never keeps the plain plan where the post gate's `acquit_dives` will still convict a rapid (for example, after a smaller cutter in an earlier operation or over carried stock where no sure grid exists).
- For rings bores (`bore_carry.rs`), this supersedes the `top_stock::dives_into` check recorded in `docs/decisions/9019-bore-rings-stock-rapid.md`. `docs/decisions/9019-bore-rings-stock-rapid.md` and `top_stock::dives_into` remain accurate for `level_stock` and other callers.

**Why:** On `main` after #9019, `top_stock::dives_into` checked every vertical rapid of the plain plan against raw stock and the program ahead without crediting the bore's own earlier cuts. That caused false raises and false `Carried stock:` notes on `Clearance`/`Retract` level links (where later-level rapids descend into space the bore's own earlier levels already cut) and on coaxial multi-hole bores with `KeepDown` links (where an earlier hole already cleared the mouth of a deeper hole). Once those false convictions were removed, reading `PriorCell::get()` instead of `PriorCell::sure()` exposed a mismatch with the post gate: a rapid cleared on the centre-sampled grid but not on the sure grid was kept in the plain plan and then held by `acquit_dives` at post time.

**Considered and dropped:**
- Check only the first rapid of each hole. Dropped: a later rapid in the same hole can still enter uncut stock if an earlier cut did not cover its full tool footprint.
- Read `PriorCell::get()` with `law_pad` in `over_mouth`. Dropped: `PriorCell::get()` is centre-sampled and can report air where `PriorCell::sure()` (and carried stock with no sure grid) still convicts the rapid at the post gate.
- Change `top_stock::dives_into` globally for all 2D operations. Dropped: other 2D ladders (`level_stock::carry_need`) have their own entry geometry and do not need per-move cut replay here.

**Cost to change later:** `crates/app/src/operation/top_stock/bore_carry.rs`, `bore_started_ranges` in `crates/motion/src/machining2d/bore.rs`. Pins: `crates/app/tests/bore_stock_over.rs`, `crates/app/src/operation/top_stock/bore_carry.rs` unit tests.

## Reference

- Issue #9161: rings bore false carried-stock raise on `Clearance`/`Retract` level links and coaxial `KeepDown` holes.
- Review of PR #9283: Op1 4 mm rings bore D12 Z20..Z12 followed by Op2 8 mm rings bore D12 Z12..Z4 with `Clearance` links must still raise and post cleanly.
- No vendor material was consulted.
