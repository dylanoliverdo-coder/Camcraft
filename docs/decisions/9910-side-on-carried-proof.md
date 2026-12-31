## #9910 - Side-on carried-stock proof bounds for facing chords, touching jaws, and helical flat arcs

**What was decided.**
1. In `side_uniform_remove`, test `holds` on the chord drawn in by `CHORD_IN = 1e-9 mm` (`w.1 - w.0 > 2.0 * CHORD_IN && holds((w.0 + CHORD_IN, w.1 - CHORD_IN), h)`), while keeping the computed chord `w` unshrunk for removal.
2. Allow `MeshQuery::resolve` in `carried_boundary_scan.rs` to split off a steel boundary whose thin side exceeds `STEP * 0.5` (`5e-7 mm`), gated by `ResolveState::thin` (`ResolveState::child` sets `thin = halved`) so at most one thin split runs between two geometric halvings while preserving `thin` across the `collect_tris_in_xy` handoff.
3. Add `Cut::helical_flat_keep` and `LevelFlatArc::helical_slice` for level rays (`direction[2] == 0.0`) through helical flat `ArcPiece` entries. Because `z(tau)` is linear in the swept angle, the poses that cut at height `p.z` form one contiguous sub-arc `[u0, u1]` (shrunk inward in Z by `HELICAL_Z_TIE + 1e-15 * |z|`, `1e-12 mm`), whose swept-disc chord is computed in closed form with zero bisection. Slanted rays (`direction[2] != 0.0`, #5435) and non-finite inputs keep the existing subdivision.

**Why.**
1. Shrinking the removed interval itself by `1e-9 mm` leaves a `1e-9 mm` skin on milled faces (`2e-9 mm` at abutting stepover-equals-diameter seams), which trips `FIXTURE_HIT_TOL` (`1e-9 mm`) in box fixture checks (`carried_fixture_side_contact/contour_wall.rs`). Testing `holds` on the inset corners avoids 1-ULP rounding drops (`6.350000000000001 > 6.35`) without leaving a skin past `FIXTURE_HIT_TOL`.
2. Splitting a touching jaw face off once between halvings reads the full contact strip at once instead of subdividing down to `2e-3 mm` leaves, while `ResolveState::thin` prevents repeated micro-splits on the residual strip. Grouping `(inside, prefer_x, thin)` into `ResolveState` also keeps `resolve` under clippy's argument limit.
3. Bracketing a helical piece between outer and inner level sections left the transition band `(z_lo, z_hi]` in bisection. On a fine-pitch helical bore (0.4 mm pitch, 110 quarter-turn pieces), `main` hit `RAY_SPENT` on the first column and fell back to the column hull in 1 s, whereas the bracket stayed under `RAY_BUDGET` per ray and ran ~20,000 golden-section evaluations on every bore column (~92 s in release). Computing the exact sub-arc horizontal slice in closed form eliminates bisection completely on level rays, handles floor/flank-top ties and setup-translation rounding via `HELICAL_Z_TIE` (matching `field_arc::ArcPiece::dist`'s `1e-12` tie hair), and runs exact side-on carries in milliseconds.

**Considered and dropped.**
- Shrinking the removed span itself by `CHORD_IN`: dropped because it left `1e-9 mm` skins that failed `FIXTURE_HIT_TOL` (`1e-9 mm`) on abutting rows and open-mesh fixtures.
- Lowering `GUARD` globally or allowing unlimited thin splits: dropped because a split placed `STEP` off a face could trigger repeated thin splits without halving.
- Outer/inner level-section bracket with bisection in the transition band: dropped because fine-pitch helical bores regressed side-on carry time from ~1 s to ~92 s and near-floor rays still risked `RAY_BUDGET` exhaustion.
- Applying `helical_flat_keep` to slanted rays: dropped because a slanted ray leaves the horizontal cross-section plane (`p.z` is not constant along the ray).

**Cost to change later.**
Low. All three changes stay internal to `crates/sim/src/stock_sim/` with no public API or serialized format change.
