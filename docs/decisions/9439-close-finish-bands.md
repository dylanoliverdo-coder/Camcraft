## #9439 - Finish passes 0.1 mm apart or less no longer cross each other's leads

**Decided.** The fence around the ring of another radial band
(`contour_whole_fence::room`) keeps a gap of 0.1 mm around the band's own
rings. When the other ring is on the air side and nearer than 0.15 mm, the
gap is shrunk to `min(step * 0.5, step - LEAD_SLACK - FENCE_CHORD_MARGIN)`
(`0.005 + 0.005 = 0.010 mm` subtracted from `step`). When `step` is too
close for any positive gap to stay inside that ceiling (`<= 0.010 mm`), the
gap cutout around `me.band.center` is omitted (`None`), so `plan_leads`
refuses leads bare instead of letting `LEAD_SLACK` or chord flattening
carry a lead sample across the adjacent ring. Outside `camcraft-motion`, a
scoped `#3704` stamp salt (`stamp_9439`) expires stale 2D Contour caches
whose radial finish pass spacing is less than 0.15 mm.

**Why.** With two bands 0.1 mm apart or less, the gap removed the near side of
the fence and the other ring with it. The leads of a later band crossed the
ring of an earlier band at one depth, and verify held the post. Below 0.011 mm,
half-step alone left `gap + LEAD_SLACK >= step`, letting short or shrunk leads
cross `other` without triggering `verify`. Bounding `gap + LEAD_SLACK +
FENCE_CHORD_MARGIN < step` and omitting the cutout below that floor closes
that slack window cleanly across linear, arc, tangential, perpendicular, and
bare entries. The distance decided it, not the count of passes and not the type
of the lead. With the
lead `none`, the crossing move was the link from the entry to the pass start:
it reads the same lead room.

The limit is 0.15 mm and not 0.1 mm. At 0.1001 mm and 0.101 mm the ring stood
so near to the edge of the fence that a lead still crossed it.

**Dropped.**

- *Do not count a lead in cleared material in the crossing check.* The check
  is a law on the path and does not know the stock. An exception there makes a
  safety check weaker for all operations. It did not change.
- *A fence for the ring with the smaller allowance too.* That ring is on the
  wall side, where no lead goes. A trial with this fence closed the entry
  link of the rough band and gave it a second dive.

**Limits.**

- The leads of close finish passes are short, or they are refused with a
  note. In the hole of the issue the finish pass meets the wall without a
  lead, as it did on `main` at an allowance of 0.08 mm.
- Bands 0.010 mm apart or less omit the gap cutout and get bare entries (leads
  refused with a note); at 0.006 mm apart or less, pairs inside the 0.01 mm
  gouge tolerance can still be cleanly held by verify rather than emitted,
  with zero silent self-crossings from 0.005 mm up.
- `own_gap` compares `other.leave - me.leave` and assumes two bands sharing a
  Z level come from offsetting one wall contour; stepped parts in
  `contour_finish_whole` with distinct-step flanges (`0.12..0.16 mm`) are
  tracked separately in #9728.

**Cost to change later.** One function, `own_gap` (plus `stamp_9439` if cache
invalidation scope changes).
