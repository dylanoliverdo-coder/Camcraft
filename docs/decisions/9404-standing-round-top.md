## #9404 - The first traverse reads the true top of a round bar that still stands

**What was decided.** A round bar of a setup before, that still stands beside the
own stock of this setup, counts to its true round, not to its mesh of 32 sides.

- The program sim refuses a bar that is turned about its own axis, so the check
  falls back to the uncut blocks (`standing_top::blocks`). That box came from the
  mesh. It now goes out to the round of #9335 (`RoundBar::bounds`), in world axes.
- The box is only made larger, never smaller. So no program that was held before
  posts now.
- The same box is behind the note about an earlier setup without an operation
  (#9357), the tilted planes and the work that a rotary turns. All of them get the
  true round from the one change.
- A bar whose stock is a model keeps the top of that model: its flat sides are
  real.

**What the post did before.** With an operation in the setup before, a job with a
turned bar did not post before this change either: the path gate (#9175) refuses each
standing stock that the program sim cannot read. The finding of the first rapid was
absent, or it named the top of the mesh. With no operation in that setup, the job did
post, and the note about the bar was absent. This change repairs the finding and the
note. It does not make the program sim read a turned bar, so a clear job with a turned
bar and an operation in the setup before stays refused, by name.

**No stamp salt.** The post, the CLI and the status of the operation calculate this
verdict again from the world, as #9164 and #9400 do.

**Dropped.**

- A finer mesh for each round stock: it changes the simulation and each stored
  stamp.
- The points of the rims in place of the box. The box is what this fallback has
  always used, and `left_of` clips it as a box. Its corners are outside of the
  round, so a tilted or turned read is on the safe side, as before.
