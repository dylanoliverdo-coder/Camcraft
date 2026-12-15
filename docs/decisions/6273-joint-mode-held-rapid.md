## #6273 - A rapid that holds A and C under a turned table in joint mode

**What was decided.** The non-RTCP trunnion pass (joint mode,
`trunnionInverseKinematics`, `crates/post/src/post/trunnion_ik.rs`) now reads
each rapid that holds A and C after the G93 solver
(`crates/post/src/post/trunnion_dogleg.rs`). A control with no tool-tip
control runs a G0 on its own machine axes, each at its own speed or in an
order the post chooses (haas.cps: Z first going up, X Y first going down).
Every such path stays in the machine-axis box of the move's two ends. With
A and C held the machine-to-part map is affine, so that box maps onto a box
in the part frame whose eight corners bound it. The pass maps the corners
and compares them with the part-frame box of the two ends, the box a rapid
proof in the part frame (#6264) covers:

- every corner within 1e-6 mm of the box: **proved**, it stays a G0
  (an untilted table, a move on one machine axis);
- else, when the script declares `trunnionTimedTurns`: **linear**, timed as
  a straight move by the stated X Y Z rates (`max_normal_speed`, the same
  rates #5313 times a turning rapid by) and handed to the script with its
  `InverseTimeFeed`; haas.cps writes it as G93 G1 on the solved line;
  a moving axis with no stated rate is refused by name;
- else: **refused by name** (operation, the two tips, A and C, the
  excursion in mm), with the two ways out (declare `trunnionTimedTurns`,
  or post with RTCP).

**Why.** The pass cannot see the part, so it cannot prove a dogleg against
the part itself; the part-frame box of the ends is the box a part-frame
rapid proof reads, and the one a tool-tip-control G0 stays in. A box check
is exact for a held pose (affine map) and cheap. A straight G93 move at the
axes' normal rates is slower than a G0 but runs on the line the IK solved.
Refusing instead of guessing a feed follows the Prime Directive: a script
that never declared timed rapids would write the move as a G0.

**Considered and dropped.**
- Subdivide held rapids until each dogleg is inside a tolerance tube: many
  G0 blocks, and the tube still needs a tolerance no machine field states.
- A machine field that says whether G0 runs straight: none exists; adding
  one is a schema change beyond this fix. The box check is safe for both.
- Proving the machine-frame dogleg against the part in verify
  (`crates/sim/src/verify/rapids_posed.rs` reads each rapid as a straight
  line): needs the post's kinematics in sim; this fix makes the posted move
  straight or refuses it, so the straight-line verify reading holds.

**Existing pins.** `haas_writes_a_solved_rapid_z_first_going_up_and_xy_first_going_down`
(`crates/post/tests/script_rotary/ab_trunnion_pass.rs`) pinned the dogleg
under a tilted table (B20), which is the defect. It now runs on an
untilted table, where the order is proved, and keeps its order assertions;
`haas_writes_a_held_rapid_under_a_tilted_table_as_a_timed_g93_move` pins the
tilted case as G93 G1 on the solved line. New pins: the three tests of
`crates/post/tests/script_rotary/ac_trunnion_held_rapid.rs`.

**Not covered.** A rapid that turns A or C on a script without
`trunnionTimedTurns` (or with a rotary that states no rate) stays an
untimed subdivided G0 as #5313 left it; haas.cps refuses it itself, a
user's script is taken at its word.

**File length.** `crates/post/src/post/trunnion_ik.rs` was already 404 lines
on main (over the 400-line law). This fix does not grow it: the pass's one
G93 solve line now calls `trunnion_dogleg::g93_feeds`, which runs the same
solve and then the held-rapid check, so the file stays 404. Its doc note is
folded into the existing #5313 paragraph. The check itself is in the new
`trunnion_dogleg.rs`. Splitting `trunnion_ik.rs` is a separate refactor and
is not part of this fix.
