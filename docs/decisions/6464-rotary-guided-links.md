## #6464 - Rotary Guided (4/5): link options - both ways and the in-cut spiral link

**What was decided**

1. **Stacked on the kernel PR #6576.** The branch started from the
   #6461 kernel (`84e77f3e4`) and has merged the kernel PR #6576 up to
   its head `0839080d7`; #6576 is itself stacked on #6299. This PR
   merges after #6576 and #6299. The containment PR #6580 (#6466) is
   restacked on this one and merges after it.
2. **A new enum, not `RotaryLinkStyle`.** `RotaryGuidedParams` gets one
   field, `links: RotaryGuidedLinks`, with `OneWay` (the default),
   `BothWays` and `Spiral`. The app adds the option with a one-line
   change after #6462 (the issue's own note).
3. **Both ways is the cut-sense law, applied per pass.** Pass `k` (from
   1) is oriented for the stated sense when `k` is odd and for the other
   sense when `k` is even, by the same #6288 reading that orients the
   one-way passes (`rotary_guided_pass::orient`). The passes advance
   `+theta`, so the other sense is the other axial direction: the
   passes alternate along the axis. The kernel never decides "up" or
   "down" itself. The link is the existing Lift (feed retract to the
   hop cylinder, index, plunge), which is short because both ends stand
   at one end of the part. The notes state the sense of the odd and the
   even passes, and that the axial travel changes sign each pass.
4. **Spiral is both ways with in-cut end links.** The link from the end
   of pass `k` to the start of pass `k + 1` is the straight blend in
   `(axial station, offset)` between the two ends. Each station is the
   same pushed-out ball centre that the passes stand on
   (`Field::ball`), read against the equator touch band
   (`rotary_guided_pass::contact`). The shared chord walk
   (`rotary_flow_pass::Walk`) flattens it to the chord tolerance and
   the swept-ball law. The kernel's jump law is read along the link's
   own travel: no two centres within half a ball radius of travel
   across the radial (the axial and the azimuth parts, as the pass law
   reads axial travel) may differ in radius by more than the ball
   radius. Then every chord is proved by the law `prove_path` reads over
   the posted moves: the ball radius (less `TOUCH`) plus the drift of the
   radial pose between the two ends of the chord (`prove_link`). Only a
   link that passes all of these is emitted, as feed moves in the cut.
5. **A blocked end takes the Lift hop and says so.** Air on the blend,
   a refused push-out, a face at or above the ball's equator (the
   contact guard, the link's only guard for the ball's side and the
   shank: the proof reads the ball alone), a walk refusal, the jump law
   or a failed proof: each falls back to the Lift hop, and its first
   move is the feed retract out of the cut. The note names the two passes, the axial station and
   the reason. A summary note gives the count of end links that stay in
   the cut. `prove_path` still proves the whole program at the end.
6. **Air splits keep their Lift links** in every option. Only the link
   between two passes (the first run of the next pass) rides the end.
7. **The default is byte-identical.** The emission loop moved from
   `rotary_guided.rs` to `rotary_guided_link.rs` without a change for
   `OneWay`: the same calls in the same order, and the same note words.
   Three digests (the hand-change cylinder, the tapered root with held
   ends and the conventional sense, the parted bar with air splits) were
   read off `84e77f3e4` before the change and are pinned
   (`one_way::the_default_links_are_the_program_the_kernel_rode_before_the_options`).

8. **The proof is a backstop, kept.** On ground that is locally convex
   about the axis the walk's own swept-ball test (`r + tol / 2`)
   implies the `prove_path` law, so removing the call turns no test
   red. It binds on concave ground between stations and on the walk's
   depth-cap branch (which accepts down to the bare ball with no drift
   term). There it turns a whole-program refusal into a hop for one
   link.

9. **An end link that leaves a containment band hops.** With the
   radial band of #6466, an end link that blends and proves can still
   ride the ground the band leaves uncut (1.91 mm outside the band on
   the screw section). The containment PR (#6580, restacked on this
   one) carries `Band::holds` in `end_ramp` and its test; this PR has
   no band.

**Why**

- The new enum (2): `RotaryLinkStyle::Spiral` means the continuous
  spiral of a full Rotary Flow band (#5584), and `SpiralLap` has no
  meaning for this kind. Neither says anything about the direction of
  the passes, which is the main part of this option. One field with
  three values is also the one-line app change the issue promises.
- The sense law per pass (3): it is the issue's own rule ("the cut
  sense alternates because the axial travel changes sign"). It keeps
  one law for the direction of every pass, so a zigzag pass cannot be
  reversed against the law by a separate "flip every second pass" rule.
- The proof before the emit (4): a link that the whole-program proof
  refuses would refuse the whole program. The Prime Directive is kept
  either way, but the issue asks for the hop with a note. So each link
  is proved on its own with the same law, before it is emitted.
- The jump law on the link (4): a link that feeds up or down a wall is
  not proved by the radial pose, the same as a pass (#6461 item 7). The
  same law, read the same way, keeps one definition of a wall for the
  kind.

**Kernel merge (#6461 at `486509c8d`)**

The kernel's ridge spacing (`rotary_guided_ridge`), its touch band
(`touch_reach`, now sizing the station bins) and its fold note were
merged in. The pass loop in `rotary_guided_link.rs` walks the family
rows that `family` spaces, so the ridge spacing reaches every link
option unchanged, and the fold note is read after `link_passes`. The
three one-way default digests were re-derived on the bare kernel at
`486509c8d` (the digest test run in a detached worktree of that
commit): `0x73db8c652dddecae`, `0xca2cf75a7471b567`,
`0xcca20d81ac3315ba`, the pins as they stood. No pin moves: the
hand-change cylinder, the tapered root and the parted bar fold no
ground concavely across their passes, so the ridge read leaves their
spacing bit for bit (the kernel's own record: only the steep screw and
the lobed rotor gained passes).

**Considered and dropped**

- Reusing `RotaryLinkStyle` with a separate `both_ways: bool`: two
  fields for one choice, and `Spiral` without both ways has no end link
  to make (a one-way pass ends at the other end of the part).
- Flipping every second pass by position (reversing the walked run):
  it would not read the sense law, and an air split or a twist change
  could give a pass the wrong sense with no check.
- A limit on the axial distance between the two ends of a link (one
  ball diameter): tried first. On the fork test it gave the same hops
  as the air read, so it was a second, invented rule for one case. The
  blend's own reads (air, contact, jump, proof) decide instead.
- A limit on the whole link's change in radius (one ball radius): tried
  first. On `spacing`'s two-lobe rotor with a stepover above the ball
  radius it sent 13 of 42 end links to the hop, each a slope the passes
  themselves ride (the program proved with every link in the cut once
  the pass law was used). It was stricter than the kernel's own law for
  no stated reason.
- A separate "the pass before holds no cut" hop for a link across an
  empty pass: no accepted part makes one (the kernel refuses a part
  that leaves a whole pass in air), and such a link would meet the
  air on its own blend and hop by that read.
- A whole-program test for the contact guard: a face the link's band
  reads while every pass misses it needs a feature between two passes
  that no pass reaches, and the stepover is under a ball diameter.
  Before #6461 `195b0f1a7` the kernel's station bins (`Field::new`)
  kept facets within the ball radius plus ONE margin while the band
  reads two; the kernel now sizes the bins by the guard's own
  `touch_reach` (merged here), so every facet the link's `contact`
  read reaches is in its bin. The link stations go through the same
  `Field::ball` and `contact` and have no margin of their own. The
  guard stays pinned on the link read itself (`end_ramp` over a
  hand-built field).
- A link as a plain blend of the two end centres in cylinder
  coordinates (not pushed out): it would float over or cut into the
  ground between the passes. The proof would catch a cut, but a link
  that floats is not in the cut.

**Cost to change later**

The option is one enum in `rotary_guided_link.rs`, and the default is
pinned by digests. A new link style is one arm in `link_passes`. The
app (#6462) maps its option field to `links` in
`rotary_guided_arm.rs`. A spindle C with limited travel unwinds at the
Lift links (#6462): a spiral program has no Lift link between passes,
so such a machine can only take Spiral where the whole program fits in
its travel; otherwise the arm's existing unwind refusal names it (read
on a trial merge with the #6462 branch: the standing screw bar on a
C of +/-200 and +/-360 degrees is refused by name for every option, and
plans on +/-3600 degrees).
