## #6264 - Swarf proves each rapid under a lean for its whole move

**Decided.**

1. The swept flank guard of #6232 (`stamp_between::guard_between`) now
   judges rapids too. A rapid that leans at either end is proved by a
   rapid model of its own (`stamp_rapid::rapid_proved`), not by the
   tip-linear model of a cut. The first rapid that is not proved refuses
   the path by name ("swarf rapid between its move ends at move N ..."),
   with the path as the refusal's ghost. An upright rapid (upright at both
   ends) is not judged here, as before.
2. The rapid model: a posed rapid posts under tool-tip control (the posts
   refuse a tilted move without it, `fanuc.cps` `tilt`), so the control
   moves the tip on the programmed axes X, Y, Z of the part frame. Each
   axis runs monotone from its start to its end. A straight G0 and each
   dogleg order are such paths, so the tip stays in the axis-aligned box
   of the two move ends. No machine setting says if G0 is straight or a
   dogleg, so the model covers both.
3. A held pose (the rapid ends on the bit-identical axis it starts on,
   item 10): the union of the flute columns of
   all tips in the box is a zonotope (the box plus the column segment).
   The proof is exact, not sampled: a facet vertex in the zonotope fails,
   and the exact triangle-triangle distance of `stamp_sweep` reads the 24
   parallelograms that hold its boundary (6 box faces at each end of the
   segment, 12 box edges swept along it). The floor is `r - tol` (less
   the 0.1 micron slack of #6232), the floor of a cut: a rapid that leaves
   a contact starts at the cut's own tolerance.
4. A pose turn (review of PR #6282): the axis path between two poses is
   the machine's. Its rotary joints can swing the axis through a
   downward direction between two upward poses while tool-tip control
   holds the tip (an A-outer head, A170 B110 to A10 B10: at A114 B75 the
   axis is [0.966 -0.236 -0.105]). The plan knows no joint, so the proof
   bounds no axis. It bounds the tool: each point of the ball, flute,
   shank and holder stands within the tool's reach `rho` of the tip (and
   of the ball centre), whatever the axis - `rho` is the stack's length
   (at least `2 r`) plus its widest radius (`stamp_rapid::reach`). The
   tip stays in the box of the move's two ends, so a turn is proved only
   where each facet stands `rho - tol` off that box (the exact distance of
   item 3, with the box as a zonotope of zero segment). A tool with no
   finite, positive stack length proves no turn: no length is assumed.
   The swarf op takes the stack from its tool (`swarf5d(.., stack)`, the
   app's `shank_of`, the same stack that stage F's dodge and the
   verifier's law (c) read).
5. The turn lift (`stamp_rapid::lift_turns`, run on the linked path): a
   rapid that turns where the turn rule does not prove it (with the
   floor at the full radius `r`) rises straight up under the pose it
   holds until both tips stand `rho` (plus 0.01 mm) over the part's
   top, turns there, and comes straight down under its new pose. This
   covers each turning rapid, the link swings of `link_swings` and the
   plan's own turns at the clearance plane alike, so `link_swings` keeps
   its single swing as before #6264. A straight rise or descent under a
   held pose moves one axis, so the guard proves it exactly, or refuses
   it by name (a column that meets the part on the way). A turn with no
   finite reach is not lifted, and the guard refuses it by name. Swarf
   adds a note with the count of lifted turns.
6. `multiaxis::rapid_in_air` is public: the pinning test reads the guard
   on each rapid of the open tube. It and `swarf5d` /
   `swarf5d_advanced` take the tool stack (a breaking change of these
   public signatures inside the workspace; each caller passes its tool).
7. Pinning tests:
   - `swarf_rapids::every_rapid_under_a_lean_on_the_open_tube_is_in_air_or_refused_by_name`:
     an independent reader (the column of each tip on the straight line
     and on the six dogleg orders, against the tube's exact distance)
     finds 81 of 856 rapids under a lean in the wall (the plan's own
     rapids past the tube's ends). The guard proves none of them, and
     swarf refuses the tube by name. The guard proves each of the 181
     link swings past 30 deg, each lifted the tool's reach off the tube
     (the test reads each tip of each proved turn at least `rho - tol`
     off the tube).
   - `swarf_rapids::the_rapid_past_the_tube_end_under_a_lying_pose_is_not_proved`:
     the rapid of the finding.
   - `swarf_rapids::a_turn_between_two_up_poses_over_the_tube_is_proved_only_by_the_reach`
     and `stamp_rapid::tests::a_turn_between_two_up_poses_whose_joints_swing_the_axis_down_is_not_proved`:
     the review's case, with its numbers (the flute's centreline meets
     the facet at (18.351190, -4.492074, 0), 18.998550 mm from the tip
     at (0, 0, 2)). Both are red under the endpoint rule of the first
     head (it returned `Clear`).
   - `stamp_rapid` unit tests: a rapid that is clear on its straight line
     but in on a dogleg is not proved; a retract along the normal and a
     single-axis move at the contact height are proved; a facet wholly
     inside the swept columns is caught; a turn is proved beyond the
     tool's reach over or beside the part whatever its poses (a pose
     straight down included) and not a millimetre inside it; a stack with
     no length or a NaN proves no turn; the lift rises a turn within the
     reach, proves its rise and turn, and refuses a descent whose column
     meets the part; bad input fails closed; the guard refuses by name.
8. The blade posts and verifies clean as before (the app's
   `swarf_generates_blade_lying_axes_and_verifies_clean` and
   `advanced_swarf_adds_the_coarse_rungs`, with the pivot law's rapid
   contract: a lifted swing keeps its pivot, since both ends rise by one
   height and the rise restates the held pose; and
   `swarf_pose_continuity` with its link ratchets). The five-axis
   catalog example's swarf op lifts 16 turns (item 10) to Z 169.01 or
   over it (its part's top plus the reach of its BN-0600 stack; both
   ends of a turn rise by one height), and still verifies clean;
   its `.nc` and `.camproj` are regenerated with `build.camscript`.
9. The swarf stamp salt (`stamp_swarf::salt`) gets a third era after
   #6021 and #6232:
   `swarf-ruled-flank-6021+between-ends-6232+rapid-reach-6264`: a swarf cache saved by a
   build without the lift (its turns not lifted) reads Stale, and the
   post refuses it until the op is generated again.
10. A held pose is the same bits, not an angle under an epsilon (second
   review of PR #6282 at 30fc74b51). The head before read a turn under
   1e-6 rad as held. Two such axes can round to two 0.001 deg angle
   words on the two sides of a joint branch: on the shipped tilt head
   (A about X carries B about Y, each -120..120) the joint rule of
   `cl::tilt_chain` keeps the branch nearest the held joints until its
   A word leaves the travel at 120.001, then takes the other solution,
   A 180 deg and B 50 deg away. A rapid is no cut, so the rule's
   continuous-branch refusal does not apply to it. The plan knows no
   joint and no travel, so it cannot tell which close pairs are such
   pairs. `stamp_rapid::same_pose` therefore reads a rapid as held only
   when each component of the two axes has the same bits (a move that
   states no pose holds the pose before it, and reads as held). Then each
   pure reading of the axis - the setup's turn, the angle words, and the
   joint solution chosen from the held joints, which is the solution
   already held - is the same, across the word's rounding and the
   travel limits. Each other rapid is a turn (item 4): proved by the
   tool's reach, lifted by `lift_turns` (item 5, the same test), or
   refused by name. A turn under 0.05 deg is refused with its own text
   ("restates its pose on an axis that is not the one it holds ... two
   rotary joint branches"), since "pose turn 0.0 deg" alone would not
   say why. Pinned by
   `stamp_rapid::branch_tests::a_rapid_across_a_rotary_branch_is_a_turn_however_small`
   (the pair is found by walking the head's A joint over +120 with
   `cl::tilt_chain::Chain::solve`; the axes differ by under 1e-6 rad,
   the A joint by over 179 deg; a facet on the shank's column half way
   through the joint move, 2.8 mm off both end columns; red on
   30fc74b51, where the rapid read `Clear`) and
   `a_restated_bit_identical_pose_is_held_and_keeps_its_joints` (the
   control: the same axis again commands the joints held, and the
   held-column proof still stands, a signed zero and the float dust
   of a pose computed twice are not held).
   What moved: the blade, the tube and the guide paths do not change
   (their tests and counts are as before). The five-axis catalog
   example gains one lift (its note reads 16 lifted turns, 15 before):
   the rapid to the raster line at Y -5.485 restates the lying pose
   [1 0 0] with float dust in Y (under the project file's six
   decimals), so it now rises to Z 169.01 and comes down again with no
   rotary word between (`five-axis.nc` gains two lines; the case is
   regenerated with `build.camscript`). The lift is air time, and it is
   the safe reading: the plan cannot show that the dust stays on one
   side of a word's rounding edge. The stamp salt of item 9 does not
   change: its third era is on no released build and not on main, so
   no cache of that era exists outside the builds of this PR's heads.
11. No over-length file grows (the same review): the Swarf arm of
   `generate.rs` reads `shank_of(&tool)` at its two calls (the file is
   main's length); the Swarf entry test of `center_cut_multiaxis.rs`
   moves to `center_cut_multiaxis/swarf.rs` (a module of the same test
   binary, not a new test target); the stack constant of `pivot5d.rs`
   moves to `pivot5d/swarf_tube.rs`.
12. The broad-phase gap from the swept box to a facet box is computed
   with `hypot`, not as the root of a sum of squares, and a gap that is
   not finite fails closed (review of PR #6282 at 14f8e012d). A finite
   gap past about 1e154 squared to infinity, and the skip `g >= need`
   read that as clear. Dropped: a check of the squared sum alone (it
   fails closed but also refuses each large, finite, clear gap that
   `hypot` reads exactly).
13. Fail-closed floor, slack, and non-finite facet propagation (review of
   PR #6282 at 4ab2a7c39): `rapid_proved` refuses `tol >= r` instead of
   clamping `floor = (r - tol).max(1e-6)`; `Zono::near_clear` bounds
   `slack = SLACK.min(need * 0.5)` and requires `d > 0.0`, so `need <= SLACK`
   never turns `need - slack <= 0.0` and passes an intersecting wall;
   `facet_boxes` and `Mesh::new` propagate any non-finite vertex or box
   as `[f64::NAN; 6]` instead of swallowing `NaN` through `f64::min` /
   `f64::max`; and `lift_turns` counts a lift only when `dz > 0.0`.
   Pinned by `stamp_rapid::tests::a_piercing_wall_with_large_tol_or_subslack_floor_fails_closed`
   and `stamp_rapid::tests::a_partial_nan_facet_fails_closed`.

**Why.** On the open tube a rapid under the pose [1 0 0] passed the tube
end with its column through the wall, and the link swings turned the
pose beside the part. No law proved either. The Prime Directive puts a
refusal before an unproved move.

**Not covered.** A control without tool-tip control that runs a dogleg
in its own machine frame under a turned table: its tip path leaves the
part-frame box. The posts' joint mode owns that case (the kinematics
are known there). The spindle head above the holder is not in the tool
stack, as in each tool law of the crate. A cutting move that turns (up
to the 30 deg of the link law) is judged by the tip-linear model of
#6232, not by this rule.

A held-pose rapid (item 3) is proved for the flute column of radius
`r - tol` only. A shank or holder wider than the ball on a tilted held
pose is not in this proof: this rule does not judge it. Only the turn
proof (item 4) reads the whole stack. The stack is judged elsewhere only
where stage F's dodge and the verifier's law (c) read it (item 4); this
PR adds no law for it (review of PR #6282 at e32a61e8e).

The turn lift (item 5) rises to the part's top plus the reach plus
0.01 mm (Z 169.01 on the five-axis catalog example). This rule does not
compare that height with the machine's Z travel or with the clearance
plane. A tall stack on a tall part can ask for a lift above the travel;
this PR adds no check for it (review of PR #6282 at e32a61e8e).

The held-pose rule of item 10 rests on the one joint rule of
`cl::tilt_chain`: the same angle words with the solution held give that
solution again. A post that solved its joints by another rule, or that
forgot its held joints between two moves of one operation, is not
covered by it; the shipped posts, the machine check and the replay all
call that one rule. The pinning test reads the rule, not a posted
program or a machine.

**Considered and dropped.**

- A smaller epsilon for the held pose, or a held pose read from equal
  0.001 deg angle words in the plan: the plan does not know the setup's
  turn that the post applies before it rounds, so equal words in the
  plan frame need not be equal words in the post.
- Solving the joints in the plan for the shipped machines: the plan has
  no machine (the item below on the machine's own joints).
- Restating the held pose's bits on a rapid whose stated axis is within
  an epsilon of it, so that it holds and the next cut takes the hair
  turn (the post refuses a cut across a joint branch by name): it puts
  a pose change on an air-to-cut move, against the approach law of
  `pivot5d` (a pose changes before the descent), for the sake of one
  lift on the catalog example. A generator that restates one ruling's
  pose with the same bits would remove such lifts at their source; that
  is a follow-up, not this fix.
- Unsigning the zeros of each stated axis before the lift: built and
  measured; the catalog's rapid differs by float dust, not by a zero's
  sign, so it changed nothing.

- The ball on the diameter of the two ends (Thales) as the tip's set:
  it covers a dogleg in any frame, but it also refuses each exit rise
  straight up a flank (the ball dips into the flank by half the rise).
  Built and measured: it refused the blade at its first exit rise. A
  single-axis move under tool-tip control is straight, so the box is the
  model.
- The tip-linear model of #6232 for rapids: it does not cover a dogleg.
- Proving a swing beside the part under one kinematic family (a tilt
  axis and a rotary about Z, short way round): the post can take the
  long way round for a rotary limit, so the model is not safe.
- The endpoint rule of the first head: a turn proved when both poses
  point up and the lowest tip stands the floor over the part's top.
  Dropped on review: the end poses bound nothing between them. An
  A-outer head moving A170 B110 to A10 B10 (both poses up) points the
  axis at [0.965926 -0.236443 -0.105271] at A114 B75; with the tip held
  at (0, 0, 2) the flute's centreline crosses a facet at z 0 18.998550
  mm from the tip, and the rule returned `Clear`.
- Bounding the axis path by the turn angle or by the great circle
  between the poses: the joints do not follow it (the same case).
- A proof from the machine's own joints: the plan knows no machine;
  that proof belongs to the post, which knows its chain. A larger
  change than this issue.
- An assumed tool length when the stack states none: a silent guess;
  no turn is proved instead.
- Refusing each link swing beside the part, with no rise: built and
  measured, it refused the blade of the app, its guide project and the
  pose-continuity fixtures - a working swarf program that the rise
  proves.
- The rise of the first head to the clearance plane only, inside
  `link_swings`: the clearance plane is not the tool's reach, and the
  plan's own turns at the clearance plane need the same lift. One lift
  pass over the linked path takes both.
