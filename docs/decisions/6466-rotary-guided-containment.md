## #6466 - Rotary Guided (containment): an angular and a radial band

**What was decided**

1. **Two optional fields on `RotaryGuidedParams`.** `angular_band:
   Option<(f64, f64)>` (start and end, degrees) and `radial_band:
   Option<(f64, f64)>` (inner and outer ball-centre radius, mm). Both
   `None` by default. The kind slice (#6462) exposes them.
2. **The angular band is stated as angles, not as a `k` range.** The
   offsets are measured from the twist curve `phi(v)`: offset 0 is the
   pass that rides the guides (pass 1 of the default family). The pass
   count depends on the stepover and the part, so a `k` range would
   change meaning whenever the stepover changes; an angle picks the
   same place in the profile every time.
3. **The band runs the same family search, open instead of closed.**
   The first pass is the band's start, the stepover search of #6461
   runs to the band's end, and the end is always a pass, so both edges
   of the band are cut. The uniform division is tried over the band
   (`n` divisions, `n + 1` passes). The band's end pass is taken and
   guarded by the same lines as every other row the search takes, so
   no guard is special to the band. The whole turn is the same code
   with `Span::TURN` (from 0 to 2 pi, closed), and its arithmetic is
   unchanged bit for bit (`0.0 + x`, `(2 pi - 0) / n`).
4. **The radial band trims what is emitted; it does not re-plan.** The
   family, the jump and equator guards and the chord walk are those of
   the unbanded program. After the cut sense is set, each walked run is
   cut where its chords cross `r_lo` or `r_hi`, and each stretch inside
   is its own run. The band is read along each chord, not only at its
   ends: the centre radius is convex along a chord, so the chord is
   split at its least radius (golden-section search) and each edge is
   found by bisection on the two monotone halves. A chord that sags
   below `r_lo` between two kept ends is cut there too. The emitter already
   links runs of one pass with a Lift link, so a re-entry takes one. The
   swept-ball proof still covers every emitted move.
5. **Refusals.** An empty band (end not after start, a non-finite
   value, a negative inner radius) and an angular band of a whole turn
   or more are refused before any work. A radial band that starts more
   than two chord margins above the largest ball-centre radius `R` is
   refused before the family (the push-out leaves every centre one
   margin past the ball radius, so centres stand up to `R` plus that
   margin). A radial band that no walked centre enters is refused after
   the walk, naming the radii the passes met. An angular band whose
   every pass stands in air gets its own words in place of the plain
   air refusal.
6. **The notes say what is left.** The angular band names its offsets
   and the degrees of the turn left uncut. The radial band names how
   many of the planned passes keep a stretch inside it (the pass-count
   note counts every planned pass), the stretches above and below it
   that are left uncut and the radii met,
   the re-entries that take a Lift link, and any stretch no longer than
   the tolerance at its edge that was dropped.
7. **The offset scan moved to its own file.** `rotary_guided_family.rs`
   was 393 lines. The scan (`scan`, `advance`, `holds`, `reach_of`,
   `SCAN`) moved unchanged to `rotary_guided_scan.rs` in its own commit,
   so the family file takes the band and ends at 269 lines.
8. **The #6461 kernel at `486509c8d` merged in (ridge spacing, touch
   band, fold note).** The kernel's spacing measure now also reads the
   cusp on the part where the ground folds concavely across the passes
   (`rotary_guided_ridge::gap(f, a, b)`). The scan moved here carries
   it: both of its `gap` calls take the kernel's form, so an angular
   band's family is spaced by the same measure as the whole turn's.
   Pinned by `containment::an_angular_band_on_the_steep_screw_keeps_
   the_cusp_on_its_saddle`: one flat of the kernel's steep screw (0 to
   60 degrees) takes 8 passes and leaves 0.066 mm; with the ridge read
   off it takes 7 and leaves 0.091 (red against the 1.5 x tolerance
   pin and the pass count). The kernel's fold note pairs each pass with
   the next round the turn (`(k + 1) % n`); for an open angular band the
   last and first passes stand across the uncut sector, so the band
   passes `span.closed` and the note reads `n - 1` pairs there (a
   closed turn reads all `n`, as the kernel does). No pinned output of
   this branch moved: the existing band fixtures fold no ground
   concavely across their passes.

9. **Restacked on the links PR #6579 (#6464); the band reaches the
   links.** This branch merged #6579 (itself on the kernel PR #6576,
   on #6299) and merges after it. #6579 moved the pass loop into
   `rotary_guided_link::link_passes`; the clip moved with it, in the
   same place (after `orient`, before the link), so `j == 0` there is
   the first KEPT stretch of a pass. Air splits are still counted
   before the clip.
10. **An in-cut end link is held to the radial band (`Band::holds`).**
   `end_ramp` reads the link's chain of centres with the clip itself,
   after the jump law and before the proof; a chain that leaves the
   band anywhere along a chord takes the Lift hop, named "the link
   leaves the radial band ... mm". Without it a Spiral end link from
   one band edge to the next rode the land: 1.91 mm outside a root
   band of 8.9 to 9.1 mm on the screw section, at feed. The other link
   kinds need no read: a Lift link (one way, both ways, an air split,
   a re-entry, a hop) leaves the band only by the radial feed retract
   and re-enters by the radial plunge after a rapid on the hop
   cylinder; the opening plunges on its radial, and the exit retracts
   on its radial. Under an angular band a Spiral link blends between
   two in-band offsets and the loop never links the last pass to the
   first, so it cannot leave the band. Pinned by `containment_links`
   (every option, both bands; the hop by name).
11. **The note counts passes, not stretches.** "cutting N of the M
   passes" counted every walked run that kept a stretch, so a pass
   split by air counted twice. It now counts each pass once.

**Why**

- Angles from `phi` (2): the passes are translates of `phi`, so an
  offset names one place in the profile along the whole part; that is
  what a programmer means by "the flank".
- Both band ends cut (3): a flank finish that stops a stepover short of
  its edge leaves a step the next operation must find.
- Trim, not re-plan (4): the issue defines the radial band on the walked
  passes ("a pass that leaves the band ends there"). Relaxing the guards
  or the spacing outside the band would plan passes whose unbanded form
  was never proved, for a gain only #6467 (flank-normal axis) can use.
- Refuse early where it is certain (5): a band above `R` can be known
  before any pass; a band below every centre cannot be known until the
  centres are pushed out.

**Considered and dropped**

- Porting only the clip into `link_passes` (no `holds`): every move
  is still proved, but a Spiral end link cuts the ground the band
  leaves uncut, which breaks "a pass that leaves the band ends".
- Clipping the end link to the band instead of hopping: the link is a
  single blend between two pass ends; a clipped link would need its
  own Lift links inside it, which is the hop with extra moves.

- A `k` range for the angular band (2).
- Reading the band only at the walked centres: a kept chord could sag
  below `r_lo` by up to the chord's sagitta (a pre-review finding).
- Masking out-of-band grid stations as air before the walk: the cut
  would end at a grid station up to half a ball radius from the band's
  edge, and the walk refuses air inside a span.
- Skipping the jump and equator guards and the wall refusal outside the
  radial band, so a screw with radial flank walls could have its root
  cut: those flanks need #6467's flank-normal axis anyway; the guards
  stay on the full rows (the stricter reading).
- A new entry function (`rotary_guided_banded`) to keep the params
  struct untouched for the parallel #6464 branch: two entry points for
  one kind; the fields conflict with #6464 only as two adjacent added
  fields.

**Cost to change later**

A `k` range or a step-count form of the angular band is a conversion in
`Band::read`. Relaxing the guards outside the radial band means passing
the band into `guard_row` and `gap`, and a new spacing argument for the
band's edge. Both bands are off by default, so neither change moves a
pinned program.
