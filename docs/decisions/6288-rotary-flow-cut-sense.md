## #6288 - Rotary Flow: the cut sense is read from geometry, not from the pick

**What was decided**

1. **The law.** The spindle turns M3: clockwise seen from the spindle, so
   its angular velocity is `-a`, with `a` the tool axis from tip to spindle
   (the station radial the emitter poses). The edge at an engagement offset
   `c` from the ball centre moves along `-a x c`. Climb is that edge moving
   against the tool's travel `t` over the part (the part's feed under the
   tool): `det[a, c, t] > 0`. `t` is the ball centre's motion in the part
   frame, the A turn times the radius plus the axial travel, so the posted
   A sign and X direction carry the same sense. Source: the up/down milling
   definition of public machining handbooks; the vector form is our own.
2. **The engagement side.** A ball posed along the surface normal cuts
   the stock on the uncut side of the pass: the band's developed advance
   from the first guide to the second (`band_shape`), the reading one-way
   raster finishing takes. Where that reads no sense (the band advances
   along the tool axis or along the travel), the side of the mesh's
   closest point to the ball centre decides (the ball riding on its
   flank). Below a mean `|det| / |t|` of 1e-3 for both, the pass states no
   sense and is refused by name (`rotary_flow_sense`).
3. **Per pass, not per band.** A lens band's passes walk opposite ways on
   either side of its pinch, so each pass is read and reversed on its own.
   The seam ramp of the lap+link style reads each pass's own walk
   direction (`seam_link`'s `walks` pair) instead of the climb flag.
4. **The spiral.** Reversing the continuous spiral's station list also
   reverses its advance across the band, so the sense stays (the reported
   bug). The other sense is the spiral of the other hand: the same advance
   from the first edge to the second, theta circulating the other way
   (`spiral_band`'s `mirror`). The spiral is wound one hand, read, and
   rewound mirrored when the sense is wrong; a mirror that still reads the
   wrong sense is refused by name.
5. **Known limit.** With a lateral shift (#6037) or on a non-revolved
   (lobed) band, the contact sits off the tool axis and adds its own term;
   the law reads the stepover side first, as the radial-pose kernel was
   built for, and falls back to the contact side only where the stepover
   side reads nothing.

**Why `rotary_flow_tests.rs` grows past the 400-line law**

The file was 675 lines on main. It grows by about 35 lines: the box
fixture's second chain moves from the top face (normal to the axis, a band
with no cut sense, now refused) to the front face, and one new test pins
that refusal next to the fixture it reads. Splitting the box suite to place
one test elsewhere would move the shared fixtures with it, for no gain in
this change. The Lift digest is re-pinned: the new value is the one the
pre-#6288 kernel (main 22faa186c) computes on the new band, where the
as-picked walk is the climb walk, so the Lift program is still bit for bit
the old kernel's.

`rotary_flow.rs` (522 lines on main) shrinks to 513.
