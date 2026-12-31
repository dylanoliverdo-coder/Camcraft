## #10191 - A wall with no thread that the drill cuts is refused at each lean

**Decided.** The rule of #10070 (a thread excuses the cut of its tap drill only
in its own piece of metal) asks the walls of a hole two times. First it asks the
steep walls, as before. Then it asks the walls of each lean, the steep ones with
them (`leaning_cut` in `tap_piece.rs`). One "no" refuses the drill.

**Why.** A wall that leaned more than 0.2 was not read as cut. A cone in a
second ear that gets down to D1 at one place has a neck, and the drill cuts that
neck too wide. The verdict of the drill reported nothing. With a 3+2 operation
in the setup there is no other verdict, and the program posted.

**What stays free.** A chamfer, a countersink, a fillet or a relief that starts
at the wall of the thread is part of its piece. It needs no thread of its own
where it stands outside D1. A cone that gets narrower than D1 needs the thread.

**Why two questions and not one with a higher limit.** The second one can only
add a refusal. Its pieces join more easily, so with one question a job that is
refused today could become free. Three things are different in it:
- Two lines are one wall if they touch at one height. The rim of an oblique hole
  leaves the wall of the thread at a point and goes away from it.
- The turns of the thread are read in the steep part of the piece, if it has
  one. The thread of a thin ear with two chamfers stops at the chamfers.
- Only the ring that the reduced drill leaves is asked. The point of a blind
  hole goes on to the axis, and the verdict of the reduced drill reads it.

**The salt in the stamp of a paired drill changed.** A saved verdict did not
read these walls, and a 3+2 program posts on the saved verdict. Each saved
paired drill is Stale one time and must be generated again.

**Costs.** The costs of #10070 are the same for a neck: a narrow place at D1
under a relief, below the end of the thread, is refused. The remedy is the size
of the drill at that place, or the thread through it.

**Dropped.**
- A higher `WALL_LEAN`: each number leaves a cone that leans more.
- To read only the narrowest place of each hole: this has no answer for a cone
  that the drill does not go through.

**Cost to change.** Low: one function in one file of the sim crate, and the salt.
