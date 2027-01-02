## #10142 - Steel in a soft jaw that no vise with sizes answers for holds the post

**Decided:** Where no other rule holds a setup, the seat check reads each block, each step block and each pair of parallels against each soft jaw of the setup. This is the case where the vise is an imported model, or where there is none. Steel in steel over the contact tolerance (`held_stock::TOL`, 0.02 mm) is a hold of the kind `fixture_in_a_jaw`. The text names the piece, the soft jaw and the distance to move.

**Why:** The rule for a jaw had one loop, over the vises with sizes. An imported vise has none, so nothing read its soft jaws, and the job posted. On the machine the piece stands against the soft jaw, nearer to the cut than it is drawn.

**The choices:**

- **The hold is on the piece**, not on the soft jaw. It is what the user moves, and it is the same as for a mod vise jaw (#9966), with the same kind.
- **It is asked last, and only in a setup that no other rule holds.** So each finding of `main` keeps its words, and one fault is not named two times, also with #10276 on `main`. The cost: a second fault of this kind is said only after the first fault is repaired. The post is refused all that time.
- **A vise with sizes still names a block or a pair in its soft jaws** (`seat_check_in_a_jaw`), and this rule is then silent. That vise reads no step block, so a step block in its soft jaw gets the hold of this rule. A test that leaves out the soft jaws of such a vise needs more code, and it only lets these step blocks through (288 pairs in 6,000 random jobs).
- **The steel as it is made.** The room between two bars, over a low step and in a nest is no steel. A round nest is read by its real wall, not by the box round it.
- **The depth is the shortest straight move out of all soft jaws of the setup.** A piece that is wider than the opening goes out of the one jaw into the other, so its way out is up. After the move the seat check has no hold for it.
- **An imported shape is not read.** A piece or a soft jaw with a model imported over it keeps its old sizes, and they say nothing of its steel. `main` has no hold there.

**Dropped:**

- the function `in_a_soft_jaw` of an earlier head of #9983. It reads a block or one bar against the face of one jaw. It reads no step block, and it does not see that the move goes into the other jaw;
- a change in `seat_check_mod_jaw.rs` to share its boxes. #10102 changes the same lines, and a box is no triangle of a nest.

**Cost to change later:** low. The rule is one file, `crates/app/src/seat_check_stray_jaw.rs`, with one call. When #10276 is on `main`, most of its jobs are held there first, and the rule can go away if #10276 also reads the wall of a nest.
