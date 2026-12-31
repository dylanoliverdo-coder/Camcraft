## #10157 - A pair of rotaries with no stated nest is read on both ways

**Decided.** Where a machine has an A and a B pair and states no nest (no
parent on either rotary), a turn between two poses with different letters is
read on both ways: the chain with A outside, and the letters. A wall on
either way holds the post. A turn that is clear on both ways posts as before.

- The joints are the ones the program writes. One solve per move runs on the
  stated track: the `Unstated` solver keeps the letters as they come for a
  pose that turns one rotary, and refuses a two-letter pose by name. No
  forced nest exists: `JointTrack::states_no_nest` tells the reading, and
  the two ways are two axis readings of the same fixed joints -
  `chain_axis` and `letters_axis` in the read loop
  (`crates/app/src/pole_swing.rs`).
- The axis on the way is read twice on those joints, with the chain and with
  the letters. A way that leaves the letters holds the move on its pieces.
- The letters way reads the joints of the stated track, so it is exactly
  what the post writes: the machine's own held state (the endless-B unwound
  turn, the nearest whole turn) and no track of its own (#10204
  SHOULD-FIX 1).
- The silent drop is gone: the stated solver accepts a pose that turns one
  rotary and keeps its letters, and a pose that turns both letters is
  refused by the solver by name, as before - the post refuses that move,
  and the check says what else is on its way for the poses it accepts.
- A trunnion mirror that states no `turnsPart` is refused by name through
  the engine door (`states no turnsPart`). The text ends with the two
  remedies of the #9864 post script (`head_tilt.rs`): "load the machine
  again, or state it on the machine page" - the loader makes `turnsPart`
  from the part tree, and no `.mch` file carries the key, so the way out
  is the machine page (#10204 SHOULD-FIX 2). "A table-table trunnion"
  names both passes, the AC and the AB, the second rotary being a B
  platter riding on A (#10204 NIT). Machines from `parse_mch` always state
  it, so the shipped machines and raw `.mch` files never reach the
  refusal.
- The pins: the five rows of the review table of #10204, each with its wall
  on the chain way at the middle of the letters' joints, taken from the
  words of the program; the same pair with no wall near either way posts as
  before; a job with one rotary or a stated nest asks nothing new; and
  every shipped machine file with an A and B pair states the nest, with a
  row that names the files that do not.

**Why one solve and two readings, and not two forced tracks.** The first
head of this PR carried the BLOCKER of its review (#10204): it built two
forced tracks, one with A forced outside and one with the letters, and each
forced track re-solved every pose under its forced nest. The A-outer solver
takes the solution nearest the held angles - for A 85 B 0 to A 0 B -175
that is A 180 B -5, not the letters A 0 B -175 the program writes - so the
wall on the real chain way (the letters' joints read on the chain) was
missed, and a wall on the phantom way false-held. The review measured it:
19 of 400 random turns missed on the A-outer reading. The control drives
the words it is given; it does not re-solve them. So the reading follows
the joints the program writes, and the two ways are the two axis readings
of that one joint path.

**Why both ways and not one finding.** The gate holds the post when its
`problems` list is not empty. A named finding "cannot be checked: the
machine does not state which rotary carries the other" would then hold
every job on such a machine, also the turns that are clear on both ways.
The issue test "the same pair, no wall near one of the two ways -> posts as
before" then fails. Reading both ways satisfies both tests: a wall on
either way is held (the safe reading, and the stricter of the two), and a
clear turn is not held. The issue allows either course ("the two ways are
read, or the finding says ..."), and this is the one that does not block
right jobs.

**Considered and dropped.**

- The forced-track route (the first head of #10204): dropped by the
  BLOCKER above. It also built a `Chain` literal per track, which breaks
  when the solver grows a second `Chain` field (#10196); the literal is
  gone with the route.
- The named-finding route (route b): `pole_swing::of` returns a `Result`
  and the finding names the missing statement. Dropped because the gate
  semantics above hold every unstated-nest job, and because the signature
  change touches four caller files (`fixture_pole_b.rs`, `part_pole_b.rs`,
  `fixture_clearance_gate.rs`, `posting.rs`). Route (a) keeps the `Option`
  signature and all four callers.
- A change to the solver (`cl/tilt_chain.rs`): the `Unstated` arm that
  refuses a two-letter pose stays as it is. Its text already names the
  missing statement ("does not state which of the two rotaries carries the
  other"); adding the way out there would edit an exact pin of an older
  test (`script_rotary/tilt_chain_joints.rs`), the same kind of change
  dropped below for `head_a_refused.rs`.

**The refusal text and the old post-script test.** The config-layer refusal
preempts the old post-script refusal (`head_tilt`'s `turnUnstated`) on the
simultaneous 5-axis path, so its text carries the field name
(`states no turnsPart`, the #10157 pin), the plain meaning the post script
gave in #9864 (`does not state whether its rotary X turns the part or
tilts the head`), and now the two remedies of that script. The #10157 pin
(the substring `states no turnsPart`) and the older `head_a_refused`
sim-path test stay green with no test edited. **Dropped:** editing
`head_a_refused.rs` to expect only the new text, which would change a pin
of an older #9864-era test. The index/turned path never calls `ac_trunnion`,
so its ask (the JS `turnUnstated` text) and the `mach4_trunnion`
unstated-rotary warning (a different machine path) are unchanged.

**Cost to change later.** Small: `states_no_nest` in
`crates/post/src/machine/tilt_chain.rs`, the read loop in
`crates/app/src/pole_swing.rs`, and the `turnsPart` refusal in
`crates/post/src/post/trunnion_config.rs`. The pins are the three tests in
`fixture_pole_b_joints_tests.rs` and the two trunnion tests in
`script_rotary`.
