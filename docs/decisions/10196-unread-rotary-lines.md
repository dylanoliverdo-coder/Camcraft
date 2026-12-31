## #10196 - A pose that turns an A or a B whose line cannot be read is refused

**What was decided.**

- A machine has an A and a B rotary, and one of the two states no `axis`, or a line that is not along X (A) or Y (B). The joint solver (`cl::tilt_chain`) refuses a pose that turns that rotary, by name. Before, it gave the letters of the path back, and the post wrote them.
- The rule is in the solver (`cl::tilt_unread`), so the Fanuc post, the Doosan DNM post and the machine check say the same text.
- A pose that turns only the rotary that can be read still posts. The other one stands at zero, so the letter is the joint angle in each nest.
- A rotary that can be read, and that is stated along -X or -Y, is refused beside one that cannot be read, with the text that a full pair has. The issue does not name this case. It posted the angle with the wrong sign.
- A trunnion with a table A along X that carries a table B along Z is no fault for the machine check. The Haas post solves that machine by itself. Fanuc and Doosan DNM have no answer for it and refuse a pose that turns its B.

**Why.**

- Without the two lines nobody can know the tool axis that the letters give. In the example of the issue it is 10 to 25 degrees off.
- One rule in the solver covers each reader of it. A check in each script would not reach the machine check.

**Dropped.**

- To refuse each lean on such a machine. It refuses A tilts that are right.
- To refuse the machine file when it is loaded. A job with no tilt runs on it, and old projects carry a copy of the file.
- To solve a rotary on any line, for example a B head at 45 degrees. That is a new function (a general two-rotary solver) and not a repair.

**Limits.**

- The rule reads a machine that has an A and a B. A machine with one of the two letters is read as before.
- A script of a user that writes the letters of the path without `chainAngles` is held by the machine check, but not on the trunnion with a B along Z.

**Cost to change.**

- Small: one module and one call in the solver.
