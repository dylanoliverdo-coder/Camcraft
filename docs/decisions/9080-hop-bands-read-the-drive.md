## #9080 - the certified hop bands read the drive, not only the prior grid

**What was decided.** The 3D Finish link certification lifts a lowered hop
over the part that stands under every wide band of the tool stack, not only
over the simulated prior stock. `LinkCeiling` gained the op's model excess
and a `swept_over_drive` read: the grid ceiling (`LinkCeiling::swept`,
unchanged) raised to the lowest tip height at which every band clears the
drive facets, read by the new `camcraft_sim::verify::part_band_ceiling`,
plus the excess. `certify_links` in the motion crate is unchanged: it keeps
reading `StockCeiling::swept_at`, which now returns the raised ceiling. The
new sim reader mirrors `bands_clear_part`'s exact composition (per facet:
its own top within the band capsule, then the highest part point over the
strip) and `prior_band_ceiling`'s short-circuit shape; a band that reads no
part contributes nothing, and a non-finite height or radius is no proof
(`None`).

**Why.** The prior grid is silent about a part feature outside the stock
outline (a lug, a wall beside the stock). `verify::bands_clear_part` reads
the part facets, so it convicts a hop the grid lowered onto such a feature:
the holder or shank meets the part and verify refuses the job, with no
explicit Retract. The certification must lift over the same bound verify
judges on, or the two laws disagree and a safe hop is refused. The excess
is the op's own (`material.excess`, the value `wide_bands` and the acquit
judge already use), so the lift acquits with the same margin the judge
applies.

**Considered and dropped.**
- Changing `LinkCeiling::swept` itself: `swept` is the grid read by design
  (#5837, #8959), and its test calls it directly; the drive read is a
  separate bound layered on it.
- Lifting on the verify side instead (acquitting more): that weakens the
  judge that catches every other lowered hop; the fix belongs where the hop
  is placed.
- Reading the drive in the motion crate (`certified_links`): it has no
  knowledge of bands or excess, and `StockCeiling` is the app's read of
  them; keeping the lift in `LinkCeiling` keeps the motion crate unchanged.
- Growing the band radii twice (once in `wide_bands`, once in the lift):
  the lift adds the excess once, on the ceiling, so a band that reads no
  part is unaffected.

**Cost to change later.** `part_band_ceiling` is one `pub fn` in
`camcraft_sim::verify` and `swept_over_drive` one method in the app; a
different bound (say, only the cutter's own capsule) changes the composition
inside `part_band_ceiling` alone. The `under(bands, excess)` signature is
used at one call site and one test.

**The end-to-end test was dropped.** A full-pipeline test (a generated 3D
Finish posting clean over a lug outside the stock outline) was built and
tried twice, and dropped. The planner facts behind it: the raster reads
every material facet as drive; a shallow facet (normal z at or over
1/sqrt(2)) pads a support whose footprint the raster machines, and a steep
facet contributes no support, so the raster never extends over it. Two
lugs were tried:

- A cube lug (a flat top at 20, shallow): the raster machines its
  footprint, and the cut it needs (over 21 mm deep) exceeds the 10 mm
  flute, so `FluteShort` is unavoidable. The program cannot post clean,
  with or without the fix.
- A steep pyramid (every face steep, to 40): the raster ignores it, as
  designed. But `certify_links` lifts the hop itself over the drive for
  tool-ball clearance (`lift_for_model`, the #5837 mechanism, which reads
  every facet shallow or steep): the traverse rode at Z41 over the apex,
  and the plunge from there down to the pass cut 40 mm with the 10 mm
  flute (`FluteShort`, then a wall of `ShankHit` and `RapidInPart`). The
  same program fails with and without the fix, so the test pins nothing.

The geometry behind the drop: with a holder whose radius equals the band
radius (20 mm holder, 10 mm band), the edge pass of the raster runs at the
part edge plus the tool radius, and the cutting holder and the hop band
reach the same circle. A lug the certification must lift over is then also
within the cutting holder's reach of an adjacent pass (`ShankHit` while
machining), or outside both reaches (the lift never engages). A clean
posting program over such a lug is not reachable with this tool, so the
row test carries the pin.

**The pinning test.** `a_hop_without_retract_lifts_over_a_lug_outside_the_stock_outline`
(in `crates/app/src/operation/finish_links.rs`) pins the fix on a
hand-built path: a hop 30 mm long over a lug that stands 6 mm from the
path — outside the tool ball's reach, inside the band's. The grid read
alone lowers the hop to Z11, `verify::acquit_traverses_by_prior` convicts
it with a `ShankHit`, and the test fails; the certification lifts it to
Z14, the holder bottom clears the lug at Z25, and verify acquits every
lateral rapid it keeps. The pin was mutation-proved: with the certify
closure reverted to the grid-only read (`swept` in place of
`swept_over_drive`), the test goes red with the `ShankHit` at move 2; the
closure restored, it is green.