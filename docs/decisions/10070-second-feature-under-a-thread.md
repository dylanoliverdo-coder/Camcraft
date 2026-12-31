## #10070 - A thread excuses the cut of its tap drill only in its own piece of metal

**Decided.** A thread excuses the cut of its tap drill only in the piece of
metal that is its own. Each other cut past a drawn wall is a gouge: the
simulation gives no credit on that axis, and the generation verdict of the
drill gives no allowance. The post is then refused.

**Why.** The pair had the axis and the walls of a hole, but no depth. Two ears
on one axis read as one hole. The drill cut the lower ear too wide, and the
program posted with 0 gouge cells.

**The cut** is what the true drill, with its point and its real depth, takes
past a drawn steep wall by more than the tolerance.

**A piece** is wall of one body that goes on with no step. A draft or a chamfer
that starts at the wall is part of it. A gap, a room, a step to a different size
or a different body ends it.

**A piece is the thread's own** when all three are true:
- **Size.** Its wall is drawn at the D1 of the thread, or its draft goes to D1.
  This is also true if the drill stops before that end.
- **Turns.** The thread goes one pitch into the cut, or through all of a thinner
  one. A shorter thread is sufficient where the piece is the first metal that
  the thread meets: over the piece, inside the height of the thread, no wall of
  a body stands inside the **major** radius. The funnel of the same hole (a
  chamfer, a countersink) is no such wall.
- **Narrow part.** Where the wall stands inside D1, the thread is there.

The depth of the thread is the bottom of its operation, else the floor of its
hole. The run-out past a through hole does not count.

**Why this rule, and not a repair of the one before.** The first form asked for
"the first wall under the mouth", in one list of walls at a time. The reviews
found four ways through it: a thin drafted ear over a straight one, the
opposite, an ear at the size of the drill (the drill does not cut it, and the
tap does), and two ears in two models. Each one is a different place to look
for the wall above. The rule asks all walls of all bodies inside the major
radius one time. It needs no mouth of the hole, so a short thread under a
counterbore or a deep countersink posts again.

**The depth of the thread is in the stamp of the drill**, and so is its major
radius. A change of the depth makes the drill Stale. Without it, a shorter tap
leaves the old verdict. Two `mcp` tests changed the depth and generated only the
thread again. They generate the drill too now, and each assertion stays.

**Two pinned readings changed with the rule.** Both are stricter:
- A drafted ear that gets narrower than D1 under its thread is refused. Before,
  a thread that went one pitch into the ear was sufficient.
- A drafted ear whose wall does not go to D1 is refused, also with a thread
  through it. A straight wall of that size is refused by `other_wall` already.

**Costs.**
- A hole at D1 that a larger room or a cross bore cuts in two is two pieces. If
  the thread ends above the room, and the drill goes on into the lower part, the
  job is refused. The remedy: draw the lower part at the size of the drill, or
  cut the thread in it.
- The pair reads the threads of the setup of the drill, as before. If the lower
  ear gets its thread in a different setup, the drill of the first setup is
  refused. The remedy is a drill operation for each ear.
- A break-through that the operation of the thread states is not in the depth of
  the thread, also where it goes into the next ear. That drill is refused. The
  remedy is a bottom in the lower ear.
- A thread of less than one pitch under a counterbore that is narrower than the
  major diameter is refused: the tap cuts that counterbore too.

**Limits that stay.**
- Two plates of one body that touch, with holes at D1 on one axis, are one
  piece: no gap shows that the second plate has no thread. The simulation reads
  all models as one body, and the verdict of the drill reads the part, the kept
  parts and the parts beside it as three. So the drill refuses two models that
  touch where the simulation does not.
- A wall that leans more than 0.2 is not read as cut (#10191). It is read as a
  wall over a short thread.
- A tap has no upper limit. A tap that starts at a lower ear, under an upper ear
  at D1 that no operation threads, posts, as on `main`: the tap goes through it.
- A wall that is not round is read at its corners only.

**Dropped.**
- To end the credit at the end of the thread: this refuses each blind hole that
  is drilled deeper than its thread.
- To give each piece its own credit in the column verdict: a column has one
  height, and the upper ear hides the lower one. The refusal of the credit on
  the axis needs no second model.
- To stamp the answer (which pieces have the thread) in place of the depth: each
  read of the status would then scan the model.

**Cost to change.** Low: one file in the sim crate (`tap_piece.rs`), and the
depth and the major radius of the thread in the pairing file. No file format
changes.
