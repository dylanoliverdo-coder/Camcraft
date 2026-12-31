## #8831 - V2 2D Contour blends: one floor for each wall edge

**What was decided.**

1. **The fit guard of a blended lap holds one floor for each wall edge**
   (`crates/pathkernel/src/recipe_contour/blend_fit.rs`, `Walls`). Before, it
   compared one least distance of the whole lap. A lap with a round at an
   inside corner of the part comes to 2.995 mm there with a 3 mm tool radius,
   and a fitted arc could come up to 0.0043 mm nearer to a different wall and
   still pass. The floor of an edge is the distance of the fitted sharp lap
   to that edge, less 1.5e-6 mm.
2. **The old floor stays.** No edge has a floor under the least distance of
   the whole sharp lap, so nothing that was refused passes now.
3. **The allowance of 1.5e-6 mm (`EMITTED`) is the rounding of an emitted
   arc.** The path puts each arc centre on a lattice of 1e-6 mm. That moves
   the centre by up to 0.71e-6 mm and each radius by up to as much. A blend
   arc has a centre that the sharp lap has not. With no allowance, 66 of 408
   laps of the probe below were refused, and a blend at a corner of a plain
   square ran on chords in place of its G2/G3.
4. **An edge that the sharp lap stays farther off than the tool radius has
   the radius as its floor.** A blend moves the lap toward the inside, so it
   may come nearer to such an edge (an island beside the lap, an edge in a
   corner that the tool does not get into) and cut nothing.
5. **A fourth choice of the fit.** The choices are now: the one fit of the
   lap; the fit piece by piece between the joints of the blends; that fit with
   each arc that is too near on its chords (before: the whole piece on its
   chords); and the one fit with only such an arc fitted again by itself.
   Reason for the last one: at a round, a fit from another start comes up to
   1e-6 mm nearer to the wall than the arc of the sharp lap, and there the old
   floor has no allowance. Without it, 18 of the 408 laps were refused.
6. **With no fit of the sharp lap to measure, the blend is refused by name**
   (`BLEND_CUTS_WALL`). Before, the lap was fitted with no measure against
   the walls. No recipe input is known that gets there; a unit test calls the
   guard itself.
7. **A V2 path of a contour with blends that was made before reads Stale**
   (`crates/app/src/operation/stamp_8831.rs`). No v1 stamp changes.

**Why.** The purpose of the guard (#8184) is that the fit takes nothing from
a wall that the sharp lap leaves. One number for the lap cannot say that for
each wall.

**Measured.** A probe that is not committed: 54 pockets (L, T and dented
shapes, with chamfers of 0.3 to 6 mm and skewed walls; 24 of the 108 shape and
direction pairs have no sharp plan), D6, a leave of 0.2, climb and
conventional, six blend radii from 0.3 to 3 mm.

| | `main` | this change |
|---|---|---|
| Blended laps planned | 408 | 408 |
| Laps nearer to an edge than the sharp lap, by more than 1e-5 mm | 56 | 0 |
| Largest loss | 0.0043 mm | none over 1e-5 mm |
| Refused by the guard | 0 | 0 |
| Arcs / lines in the fitted laps | 6212 / 6610 | 6160 / 6651 |

**Known limit, not changed.** The measure reads an emitted arc at the radius
of its start and at that of its end, but to the end points of the arc only,
not to the end of the circle at the other radius. It can so miss up to about
1e-6 mm (5e-7 mm measured on a square pocket). That is under the rounding
of item 3. With the exact measure, the old floor of item 2 would put the
blends of a plain square on chords.

**Considered and dropped.**
- *Say "the least distance of the whole lap" in the texts and keep the
  guard.* The issue allows it. The loss is inside the fit tolerance, but the
  guard exists to remove that loss.
- *No allowance on the floor of an edge.* See item 3. #8184 dropped a
  tolerance on the floor of the whole lap; that floor still has none.
- *The chords of the sharp lap as the floor.* They are up to 1e-6 mm nearer
  at a round, and they do not help an arc at a straight wall.

**Cost to change later.** One function (`Walls::of`) sets the floors.
