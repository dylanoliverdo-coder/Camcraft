## #10108 - A first turn is proven clear by planes about the work

**Decided.** The law of #9914 reads the first turn of a rotary operation. Where
a rapid rate is not stated, it reads each place that the axes can be at, and
refuses a turn that needs more than 65536 places. It measures to the cylinder
that holds all the work. A flat or a square bar fills little of that cylinder,
so right jobs were refused. Now a proof is asked first (`FirstTurnProof`).

- The work is put behind 182 planes: 36 directions about its line, each at five
  leans along it, and the two ends. All the metal is behind each plane: the
  corners of the part and of the stock, the true round of a declared bar
  (#9852), and the line of the work, because the field reads the place from
  the line to the skin as metal.
- A part of the turn is clear when each piece of the tool is in front of one
  plane by more than it can move in that part. A part that is not clear is
  halved. When all the parts are clear, the turn is clear, with no place left
  out: each order and each speed ratio of Z, A and B is in there, with X and Y
  at the target.
- The spindle housing that the machine states is one more piece of the tool, as
  in the law of the fixtures (#9993).
- A table that can wrap can go round to the same pose the other way (#9841).
  The proof is asked for each way round, and all of them must be clear.
- The proof gives "clear" or nothing. It never names a strike. A turn that it
  does not prove is read as before, with the same places and the same limit.
  Thus a verdict can change in one direction only: from "cannot be judged" to
  clear, with a proof.
- In that reading, a place that is in front of a plane is not looked up in the
  field. It cannot strike there, so no verdict comes from that.
- The refusal for too many places names the axes with no rapid rate and says to
  state it in the machine file. That ends this refusal: with each rate stated
  the ways are lines, and no places are counted. The same words are used where a
  fixture is not judged for that reason.
- With each rate stated the work is read on the posted way only, and a fixture on
  each way round. Where a table can wrap, the refusal for the work says that, with
  the words of #9841 (`rollover`), so that nobody takes the stated rates for a
  check of both ways.

**Why planes.** The stock before the first cut is a bar or a block, so planes
are near to its skin. The proof needs the corners of the mesh only, no cells,
and it does not depend on the size of a cell.

**Considered and dropped.**

- The largest standing radius of the field near the tool, as the issue
  proposes: it needs the field, which is the slow part, and the radius between
  two rays is not known. That gives no proof.
- The planes as the measure of the old reading too: a turn that was refused
  could then pass with parts of 1 mm that are read at one place only.
- The proof with the stated rates taken into account: a turn that is clear at
  each place needs none, and one proof is then right for each machine file.
- More than 65536 places: slower, and no proof.

**Limits.**

- A turn that passes the work by less than about 2 mm can need more parts than
  are read, and is then not proven. A square bar of 50 mm with the first pose at
  A40 B180 and a holder of d63 is one. Work that is hollow on the side of the
  tool, with no stock over it, is not freed. Such a turn can still be refused
  while the rates are not stated.
- A housing that the machine file does not state is not in the proof.
- Where the first rapid is at the clearance height or higher, X and Y move with
  the turn (#9914). The proof does not read that.
- The old reading has the cutter, the shank and the holder, on the posted way
  round only. A turn that it reads to its end passes as before, also where the
  proof does not hold because of the housing or the other way round.
- A strike that is less than 1 mm deep and only between the orders can still
  pass where the old reading goes to its end (#9914).

**Cost to change later.** Small: one file, `verify/rotary_first_hull.rs`.
