## #5793 - Swarf on a twisted ruled blade

**What was decided**

1. **The ruling of a saddle facet is an asymptotic direction.** Where the
   field analysis (`multiaxis/ruling.rs`) finds no developable ruling, and at
   least half of the curved, answered area is saddle ground (the two principal
   curvatures have opposite signs, and the smaller is at least a tenth of the
   larger), the region is read as a twisted ruled surface. Each saddle facet
   holds the direction of zero normal curvature (`multiaxis/twist.rs`). This
   branch runs only where `main` refused with "swarf found no ruling to
   follow". No program that generated before changes.
2. **Of the two asymptotic directions, the one that stands is taken.** A
   saddle has two. The pose takes the one with the larger `|z|`, pointed up:
   the straight line from the bottom edge of a blade to its top edge. On the
   blade of the issue the other line is level and turns with the height, and a
   tool on it lies across the blade, outside the 60 degree tilt cone of the
   report.
3. **A twisted region has no single pass direction, and none is refused for
   it.** The standing rulings are steep, so the flank is cut by the waterline
   rings of the swarf plan. The raster direction is the level direction that
   the saddles curve least along (it matters only on shallow ground). The
   refusals "the ruling runs along Z" and "the ruling turns across the region"
   apply to the developable branch only, as before.
4. **Every twisted pose is proved; the proof covers the whole flank column.**
   A flank on a twisted ruling is tangent at one point. Farther along the
   ruling it stands `r(1 - cos phi)` in the surface, where `phi` is the turn
   of the normal. The pose starts on the ruling and is lifted toward the
   contact normal through a fixed ladder (0, 0.25, 0.5, 1, 2, 3, 5, 7.5, 10
   degrees). The first step whose flank column is proved in air is the pose
   (`multiaxis/stamp_twist.rs`). The proof is the every-point column proof
   that `main` got with #6021 (`stamp_flank::column_proved`, behind
   `stamp_link::flank_clear`): the ball centre is a sample, and a span between
   two samples is halved until the nearest-point bound holds the floor
   `r - tol`. It fails closed on a spent budget, a NaN read or an axis that is
   not a unit vector. (The PR's own proof, a fixed step with a floor of
   `r - tol/2` and a lead sample, was dropped at the merge of `main`: see item
   9. The rim point of the quick pass on PR #6023, 0.063 mm in the flank
   between the centre and the first sample, stays a pinned test.)
5. **No step proved means the program is refused by name.** The refusal names
   the move, the ball centre, the ruling and the tolerance. It does not fall
   back to the lean law for that station.
6. **The twist is reported in the notes of the path.** The note gives the mean
   rate the normal turns about the ruling (deg/mm) and the error a flank on the
   ruling would carry over the cut height.
7. **The ball cuts the flank.** The swarf plan of this kernel is a ball raster
   with rings, tangent to the model at the plan tolerance under each pose. The
   lift moves only the flank above the ball. The surface accuracy stays that
   of the ball path.
8. **Each pose of a twisted region answers to the column proof.** On a region
   that holds a twisted ruling, the poses that the twisted law does not state
   (the hold, the lean law's fallback and the facet-plane ruling, at a rim or
   cap edge, a level floor, or a rim facet whose ruled bit is cleared) are
   proved by the same column proof as item 4 (`stamp_twist::pose_clear`).
   Since the merge of `main` (item 9) a developable region answers to that
   same proof: it is `main`'s own `flank_clear`, so a developable program is
   posed as on `main`. The exit rise (`stamp_rise`) keeps `flank_clear` as
   its precondition: its proof is the exact sweep of `stamp_sweep` that
   follows. (Added after the same quick pass.)
9. **Merge of `main` at `103e8ecb5`: `main`'s proofs win, the PR's copies
   go.** `main` had gained the every-point column proof (#6021, #6052) and
   the guard of the finished path between the move ends (#6232,
   `stamp_between::guard_between`). Taken: `stamp_link.rs` as on `main`,
   whole; `guard_between` after `guard_turns` in `swarf.rs`, unchanged;
   `main`'s #6021 check of the ruled pose, through `pose_clear`. Dropped: the
   PR's `stamp_link::flank_floor`, `stamp_twist::PROOF_SHARE` and the lead
   sample, which did the same job with a fixed step. No guard of `main` was
   dropped or loosened.
10. **The way to each pose of a twisted region is proved, not only the
    pose** (`stamp_twist::between`). After the merge the guard of item 9
    refused the blade of this PR's own test, correctly: stations proved one
    by one say nothing of the poses the control holds between them. Two
    causes were read on that blade. (a) An entry out of air: the standstill
    swing of #3414 turns the tool about its tip, which moves the ball
    `r (new pose - old pose)` off the plan's centre (0.9 mm here), so the
    plunge came down across the plan's line and stood 0.023 mm past the
    tolerance. (b) Turns between two proved poses a millimetre or less apart:
    the ruling is read per facet and the lift is a ladder step, so the pose
    jumps (6.2 degrees over 0.14 mm at a blade end: the next facet's ruling,
    and a lift of 3 degrees after one of 0.25), and the turn stood the flank
    0.006 to 0.022 mm past the tolerance. Chosen:
    - On a twisted region, after the standstill swing the stamp posts one
      rapid in air to the tip under the plan's own ball centre, so the cut
      comes down the plan's line under the pose it will hold.
    - For each cutting station of a twisted region, the stamp proves the move
      into it with the sweep of `stamp_between` (the same model as the guard:
      straight tip line, great-circle turn). Where the sweep is not proved,
      the pose is lifted toward the contact normal by the first later step
      of the ladder whose column and whose way are both proved. Where no
      step does it, a cut at least 0.5 mm long is halved at the middle of
      the plan's centre line (the ball keeps the plan's path) and each half
      is posed and proved as its own station. The halving stops when the
      station list has doubled.
    - Where neither helps, the stated pose stands and the guard refuses the
      program by name. The guard is unchanged and stays the judge of every
      move; the stamp only chooses among proved poses and adds proved
      stations. On the test blade six stations were lifted (to 1, 2 or 5
      degrees) and none was halved.
    - A turn past the link threshold (30 degrees) is not touched: it is the
      link law's, through air.
    A developable region takes none of this (`twist` is empty), so its
    programs are posed as on `main`.

**Why**

- The issue asks for the ruling as the direction of zero normal curvature and
  for a report of the twist error. Items 1, 2 and 6 are that.
- Prime Directive: a flank on a non-developable ruling is in the surface by
  construction. Thus the pose is never taken as "surface truth" (the
  developable law does that). It is stated only with a proof, or refused.
- The half-radius step of the flank sweep that `main` had when this PR was
  written proved its samples only. With that step and a sample floor of
  `r - tol/2`, the independent sweep of the new test found a twisted pose
  0.054 mm in the blade at a tolerance of 0.05 mm, between two samples at the
  blade rim. Item 4 closes that for the new law, and item 8 for each other
  pose of a twisted region. #6021 closed it on `main` for every region, and
  item 9 takes that proof.
- Item 10: the Prime Directive. A program whose flank is in the part between
  two proved poses must not post, and the guard of #6232 sees to that. A
  twisted blade that is refused for it is safe but is not the fix of #5793,
  so the stamp has to pose it so that the whole move is proved. The lift is
  taken before the halving because the poses jump at facet borders and
  ladder steps: a shorter move does not make such a jump smaller.
- Containment (item 1) keeps the change off each path that generates today:
  no golden output, catalog case or heavy lane can move.

**Considered and dropped**

- *The level asymptotic direction* (the tool lies along the blade, as on a
  developable tube). On the blade of the issue it is outside the tilt cone, it
  turns 30 degrees over the height and 90 degrees between the sides, and its
  flank error over a 60 mm blade is larger.
- *A straightness test* (walk the asymptotic line across the mesh and prove
  that it stays in the surface, so that a saddle that is not ruled is refused
  at the analysis). Dropped for cost: it needs a spatial index that the field
  analysis does not have. The flank proof guards the output instead: on a
  saddle that is not ruled the pose is lifted, or the program is refused at
  the stamp.
- *Twisted facets inside a developable region* (a part with a tube and a
  twisted blade). The developable branch is unchanged, so such a part keeps
  the behaviour of `main`. Follow-up issue #6022.
- *Fall back to the lean law where no lift is proved.* It gives more programs,
  but the pose then swings off the blade in the middle of a flank, and the
  fallback proof has the half-radius step.
- *A new flank-contact path (one pass of the flute along the ruling, with the
  error distributed between two rulings).* That is a new operation plan, not a
  fix of the ruling test. The swarf kind of this kernel finishes with the ball.
- *The tilt cone on the twisted pose.* The developable swarf pose does not
  apply `max_tilt_deg` (the ruling is the pose). The twisted pose keeps that
  behaviour. The machine limits check the posted angles.

- *Halving alone* (item 10). Tried first. It did not converge: the pose
  jumps at a facet border whatever the length of the move, and a half of the
  0.14 mm move still turned 6.3 degrees and was refused.
- *A looser guard, a looser test tolerance, or the test ignored.* Never: the
  guard is correct.
- *A smoothed ruling field* (the ruling per vertex, interpolated), which
  would remove the jumps at their cause. That is a change of the field
  analysis and of each twisted pose; the lift repairs the same moves inside
  the stamp.
- *The re-centre in air on a developable region too.* It would change posted
  developable programs, which are `main`'s. Not this issue.
- *An entry along the contact normal* (the mirror of the exit of
  `stamp_rise`). Not needed on the fixture once the plunge runs the plan's
  line; an entry that is still not proved is lifted, or refused by the
  guard.

**Limits (not exercised or not solved)**

- The re-centre of item 10 is one more rapid in air, at the height where
  the plan ends its own rapid. Like each rapid it is not judged to the
  tolerance by the guard of #6232.
- The stamp sweeps each posed cut of a twisted region one time and the guard
  sweeps it again: a twisted program takes about twice the guard's time (the
  test blade: about 35 s in a debug build, 13 s of it in the guard).
- The readings at full size below were taken before the merge of `main` and
  were not run again.
- The reported STEP file was not run. The fixture is the same blade built in
  code as four bilinear patches with 1.5 mm to 2 mm facets. A STEP
  tessellation with long thin facets can read fewer facets as saddles.
- Readings on the blade of the issue at full size (60 x 6, 40 high, 30
  degrees, ball D6), one release run, each posed cut swept each 0.25 mm over
  80 mm of flank: at tolerance 0.05 mm, 12678 moves, deepest flank 0.0357 mm;
  at tolerance 0.01 mm, 34409 moves, deepest flank 0.0085 mm. 97 percent of
  the posed cuts lie within 18 degrees of the true ruling.
- A blade that twists fast relative to its chord reads partly as developable
  far from its striction line, and takes the developable branch as on `main`
  (seen at 150 degrees over 12 mm). Follow-up issue #6022.
- The 60 degree turn over 20 mm is refused: at the blade ends no lift of the
  ladder is proved.

**Cost to change later**

- The direction choice is one function (`twist::standing`), the ladder one
  constant (`stamp_twist::LIFTS_DEG`), the region test two constants
  (`ruling::TWIST_SHARE`, `twist::RATIO_SADDLE`). `ruling::Field` gained two
  public fields (`twist`, `twist_rate`); no code outside `ruling.rs` builds a
  `Field`.
- A change of the column proof (`stamp_flank`) moves the lift of each twisted
  pose, and the proof of each developable pose, as on `main`.
- The way law is one function (`stamp_twist::between`) and one constant
  (`stamp_twist::PIECE_MIN`), called at one place of the stamp's pose loop;
  the re-centre is one line of the stamp's emission behind the `twisted`
  flag. Both are off where `twist` is empty.
