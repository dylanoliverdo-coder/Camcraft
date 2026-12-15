## #5621 - A closed chamfer boundary whose tip offset loses a span cuts the rest and names the skipped stretch

**What was decided**

1. A closed 2D Chamfer boundary with a positive tip offset no longer
   refuses when the offset round trip loses a span of the selected
   boundary (refusal 3 of #5621, "the tip offset of ... loses a selected
   boundary span"). The ride runs the offset loops as before.
2. The edge break is declared only on the kept stretches: the parts of
   each selected loop that lie in the 0.011 mm tube round the restored
   boundary (the same tube and the same test as before, now with
   `keep_inside = true`). A kept stretch that crosses a loop's seam stays
   one stretch.
3. Each skipped stretch gets one `Toolpath.notes` line: the tip offset,
   the skipped length and its two end points, and what to change ("pick a
   smaller tip offset or a wider boundary to cut it").
4. When nothing of the selected loops is kept, the old refusal text stays.
   The loop-count refusal ("folds, disappears, or changes the selected loop
   count") is unchanged.
5. When no span is lost, the break is the whole selected loop as before,
   so such a path and its records do not change.

**Why**

- The issue asks that 2D Chamfer cut the stretch it can reach and name the
  stretch it skips, not refuse the whole operation. The reporter's band
  has short spans near its feet that the cone cannot reach at its offset.
- The #3153 / PR #3251 rule is "refuse that partial ride before it
  declares an edge break on the complete selected edge". This change keeps
  that law: a partial ride never declares a break on a span it skips. An
  edge break is permission to remove, so a break on a skipped span would
  let verification accept a cut there that was never promised. With the
  break on the kept stretches only, any cut the ride leaves on a skipped
  span is judged by verification as an ordinary cut against the model.
- The offset loops are the same loops the old code rode when nothing was
  lost: each point of an inward or outward offset stands at least the tip
  offset from every selected boundary, so a skipped span gets less cone
  contact, never more. The motion pins check that distance for every feed
  move.

**Considered and dropped**

- Keep the refusal and only name the lost span. Dropped: the issue's
  expected result for refusal 3 is the partial cut with the skipped stretch
  named.
- Declare the break on the whole selected loop. Dropped: see "Why"; it is
  the case that PR #3251 refused.
- A chamfer-width allowance on the tube. Dropped as in PR #3251.

**Cost to change later**

Small. The change is local to `chamfer_picked` in
`crates/motion/src/machining2d/chamfer.rs` (`seam_joined`,
`skipped_note`). Going back to the refusal is one branch.

**Found while pinning**

- The old round trip also lost short stretches of a curved boundary next
  to a square corner (an arc that meets a straight span at 90 degrees):
  the sharp restore gives back a straight-edged corner exactly, but not
  the curve, and there the cone axis stands farther off than the tip
  offset (2.15 mm against 1.5 mm on the pinned R27.5 arc). Such a band
  was refused before; it now generates and names each stretch (0.874 mm
  on the pin). This is likely the reporter's R22.5 crown band.
- A sketch chamfer credits no break against a kept body (#4649,
  `closed_chamfer_kept.rs`): any ride that touches the body is a blocking
  `StockChamferGouge`. The partial band gives the same findings as the
  same band without its skipped legs, so the change loosens nothing there.

**Not exercised**

The reporter's real part and band (R22.5 crown) are not available; the
pins use made-up bands of the same shape: an arch round an R22.5 inner
crown, 5 mm wide, with 1.5 mm wide legs 2 mm long (motion,
`crates/motion/tests/edges_edm/chamfer_band_span.rs`), and a U band round
three top edges of a box (app, generate + verify + post,
`crates/app/tests/contour_dxf_sketch/closed_chamfer_band_span.rs`).
