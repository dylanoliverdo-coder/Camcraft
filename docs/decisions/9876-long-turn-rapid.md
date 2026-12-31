## #9876 - A rapid that turns back through the bar holds the post

**Decided.** The post gate has one more clause, `rotary_turn`. It reads each
rapid of the five rotary kinds on the joint angles that the post writes, on
the machine that is mounted now. The first rapid that goes through the part
or the stock on that turn holds the post. The finding names the operation,
the move and the two poses.

- The joints come from `JointTrack`, the solver that the machine check and
  the post use. There is no second rule for them.
- The clause runs only where A is the outer factor of the A and B pair (a
  head A that carries B, a table A under a head B, a table B that carries A).
  On each other machine the letters are the joints, and `rotary_hits` reads
  the right turn.
- It runs only for a post that writes solved joints: its script has the name
  `chainAngles` (Fanuc and Doosan DNM today, and a user's copy of them).
  Haas, Tormach and LinuxCNC write A alone and count on through 180. They
  make no long turn and are not held.
- Before it builds the field it compares the tool axis on the joints with the
  axis on the letters. When no rapid differs by more than 0.01 degree, the
  clause ends there.
- A path or a tool that cannot be judged is refused by name.

**Why at the post.** The coordinator decided "hold first, from the posted
letters". `rotary_hits` runs at Generate. There the post is not known, a
machine that is mounted later is not judged, and a change needs a staleness
salt for each saved rotary job. At the post none of these apply.

**Considered and dropped.**

- The joints as a second read in `rotary_hits`: it holds right Haas programs
  (the issue measured 2 of 3) and makes saved jobs stale.
- A refusal of each rapid that turns more than 180 degrees: it also holds a
  long turn that is clear of the work.
- A on past 180 where the travel permits it: this changes posted text. It is
  the second step, with its own issue.

**Limits.**

- Cuts are not read again: the solver refuses a cut whose joints jump.
- The first rapid of an operation starts on its own pose, as in `rotary_hits`.
  The turn from the operation before it is not judged.
- The other 5-axis kinds are not read here. The issue is about `rotary_hits`.
- A script that is given at the post is judged too. When the mounted post
  solves joints and the given script does not, the gate still judges the
  mounted post. This is the strict side, as for "Do not touch".

**Cost to change later.** Small. The clause is one file in `sim`
(`verify/rotary_turn.rs`) and one in `app` (`operation/rotary_turn_law.rs`).
No stamp and no project file knows it.
