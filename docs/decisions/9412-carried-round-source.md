## #9412 - An operation on an uncut round bar of the setup before reads the true bar

**What was decided.** When a setup takes the uncut round of the setup before, and
the source of an operation is the stock, the job judges the box of the true round.
Before, it judged the box of the mesh of 32 sides. With a side of the mesh on top,
that box is lower than the bar: 0.24 mm at 100 mm, 0.72 mm at 300 mm.

- `round_top::carried_box` takes the round from the carried mesh (`RoundBar`) and
  its exact box (`RoundBar::bounds`). `collect_job` puts it in the place of the
  material and of the stock box. So the R plane law, the rapid law, the holder law
  and the check of the first rapid at generate all read it.
- The box only gets larger, on each side where the mesh is inside the round. So no
  rapid that was held before posts now.
- A bar that the setup before did cut keeps its reading: #9336 already takes it out
  to the round. An uncut bar now has the same.
- The refusal of a Face under the stock bottom still reads the box of the mesh. The
  true bottom is lower, and it would loosen that refusal.

**A stamp salt.** A stored path of this source and this stock reads Stale one time,
only where the box moved (`stamp_9412`).

**What the user sees.** The height "Stock top" still comes from the mesh, as for a
declared bar. So a drill with its R plane at "Stock top" on such a bar is refused.
The message names the true top. An offset of 1 mm repairs it.

A drill beside the crest is refused in the same way, also where the hole is clear:
the box has one top, and the R plane law takes it at each hole. On a 300 mm bar with
a side of the mesh on top, a 6 mm hole at X27 with its R plane at Z299.5 posted
before, with 1.43 mm of air. With a corner of the mesh on top it was refused before
too. The way round is an R plane at or over the top of the bar. #9709 has the
repair: read the height of the round at the hole.

**Some paths move too.** The generators read the same box. An operation that takes
its outline or its top from the stock now cuts to the true round of such a bar: a
Face on a 100 mm bar with a side of the mesh on top starts its levels at Z100, not
at Z99.759, and its rows end 0.24 mm further out on each side. Contour, Pocket,
Trace and Engrave on the outline of the stock go out to the round in the same way.

**Dropped.**

- The mesh of the bar in the place of the box. The rapids beside the bar would be
  read more exactly, but some rapids that are held now would post, and each path of
  such a setup would move, not only the ones that read the box. That is a different change.
- The repair in `material_of`. It has no operation, so it can not tell a cut bar
  from an uncut one, and the paths of cut bars would move.
- A finer mesh for each round stock: it changes the simulation and each stamp.

**Cost to change later.** Small: one function, one call, one salt.
