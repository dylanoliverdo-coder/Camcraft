## #7057 - The v0.32.0 fig8 goldens and readings follow four merged PRs

**What was decided.** The fig8 goldens and the 3D Pocket readings are
recorded again. A bisect of the first-parent merges `v0.31.0..2ed536ade`
found four merges that change the moves or the readings, and the diff of one
more shows why a note goes. No merge is reverted.

| Merge | Files | What moves | Intended by |
|---|---|---|---|
| #6319 (solidcore 3e0426aa) | 2D Offset and 2D Pocket goldens | at most 0.0007 mm; same cut lengths and feeds; collinear vertices on straight chords differ | #6304, `6304-solidcore-record-v5.md` |
| #6667 (region union) | 2D Offset and 2D Pocket goldens | at most 0.0009 mm; 3 collinear vertices come back in Waterline Auto | #3035, `3035-union-all-chunking-and-inner-cancel.md` |
| #6184 (2D entry rapid) | 2D Offset goldens | Z only: a lower level's rapid stops 2 mm higher and the helix feeds that height, 3.0 mm for each turn in place of 2.5 (the law is at most one helix diameter, 3.2 mm) | #6138, `6138-2d-interlevel-rapid-margin.md` |
| #6604 (stock footprint for Outside) | the Rings Outside and Waterline Outside notes | the note "the outer edge of this area is a wall in the stock" goes. Before #6604 the Outside case had no stock footprint, so each start ring read as a wall. The first ring stands 0.57 mm inside the stock edge, not on a wall. Read from the diff, not bisected | #6482, `6482-outside-air-dive.md` |
| #5947 (flat floor band) | `FIG8_POCKET_3D` readings | the Z20 top face is cut over the face only, not as a full lap | #5446, `5446-flat-floor-band.md` |

**The readings of #5446.** The decision file of #5446 left the table red:
`leave` and `over` were not traced. Traced here, 3D Pocket Inside, before
and after #5947:

- `leave` 68 -> 2225: the 2225 flat feeds at Z20. They are the band over the
  top face, inside the grown part outline, thus outside the XY reach that
  the measure uses. The full lap there was 7455 mm; the band is 3020 mm.
- Flat cuts under Z20: 2618 before, 2620 after, 26 and 28 of them differ.
  At Z5 the flat cut length is 4922.5 mm in both.
- `over` 123 -> 274, `lifts` 98 -> 151: each band island has its own helix
  entry and first ring. The stock over Z20 is 2 mm, so those rings are
  2 mm deep. The worst engagement (180) and the full-width count (5) do not
  move.
- The part of the region outside the band is now cut from Z22 to Z5 in one
  level (17 mm, stepdown 20 mm, flute 20 mm), not from Z20 to Z5.
- The verifier gives no warning, before and after.

**Gouge check.** Each new golden and the new 3D path were measured against
the part facets with a flat cutter of radius 4 mm. No golden has part metal
over the tip inside radius 3.992 mm, rapids included. The 2D Offset goldens
and the Waterline Inside golden have wall facets 5 to 8 um inside the radius,
the same before and after. The
3D path has none inside 3.995 mm. The warnings of the goldens do not gain a
kind or a count; the `ShankHit` counts of the 2D Pocket fall with the vertex
counts.

**Dropped.** A new record of the goldens without these readings.
