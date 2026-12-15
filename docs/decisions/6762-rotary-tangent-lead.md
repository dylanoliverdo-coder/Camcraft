## #6762 - Rotary Flow: the tangential lead-in and lead-out (part 1, the shared lead module)

**What was decided**

1. **One lead option, named like the 2D lead.** `RotaryLead { None,
   Tangential { radius } }` (motion `multiaxis::rotary_lead`), the field
   `pass_lead` on Rotary Flow. `None` is the default. The name and the radius
   law are the 2D Contour's `Lead::Tangential`: a HALF circle of `radius`,
   tangent to the pass at the join. The tool comes down to `2 * radius` off
   the pass start, moves parallel to the pass (backwards), curves over and
   meets the start moving along it; the lead-out mirrors it at the pass end.
   The field is `pass_lead`, not `lead`, because Rotary Flow already has the
   lean `lead_deg`.
2. **The plane and the pose.** The half circle lies in the plane of the pass
   travel at the join and the station radial (the tool axis) there; its
   centre is `radius` off the join on the side of the tool axis, normal to
   the travel. The tool holds one pose through each lead: the pass's start
   pose (the lean law at the start along the pass travel) for a lead-in, the
   pose the pass ends on for a lead-out. The approach to a lead-in is one
   plunge from the index (or the opening) on the hop (or clearance)
   cylinder over the pass start, straight to the top of the circle, under
   that same pose; the lead-out's top is left by today's retract or exit
   move to the cylinder over the pass end. With no lean, that pose is the
   radial at the join, the same pose as the index station over it, so the
   rotary axis does not turn from the index to the pass start.
3. **Where a lead applies.** Every place a Lift hop joins a pass: the
   opening onto the first pass, every index-and-plunge onto a pass (inside a
   band, between bands, and a Spiral / SpiralLap seam that falls back to the
   Lift hop), every retract and exit off a pass, and the continuous spiral's
   entry and exit. A seam ramp that stays in the cut takes none.
4. **Not proven, not written.** Every lead is read before it is posted:
   the circle stays at or under the hop cylinder (radial component of each
   chord point), and the whole chain - approach, chords, and the first pass
   chord (lead-in) or the rise off the top (lead-out) - is read by the
   swept-ball law `prove_path` uses (ball radius less `TOUCH`, plus the pose
   drift between chord ends). A lead that fails is not written: the pass
   keeps today's plunge or lift, and a note names the pass and the reason
   ("Rotary Flow: pass 1 of band 1 keeps its plunge - the tangential lead-in
   is not written: ..."). A last note counts the leads written. The
   whole-program proof still reads every move afterwards.
5. **Door.** The kernel (`validate_numbers_as`), the command door and the
   file loader (`OpParams::stored_refusal`) refuse a radius that is not
   finite or not above 0 by name ("the tangential lead radius must be a
   finite number above 0 mm").
6. **Off is bit for bit.** With the lead off every driver call is exactly
   the emitter call it replaces (`open`, `link`, `retract`, `exit`, `pass`,
   `pass_helix`); `open` and `link` are split into `open_above` / `index`
   plus the old plunge, which compose to the same moves. The file key is
   written only when a lead is on (`Option<RotaryLeadDto>`, absent = off, no
   version step), and the edit stamp adds bytes only when a lead is on. The
   Lift digest and the whole rotary_flow suite are unchanged.
7. **Shared for Rotary Guided.** The lead law (`rotary_lead`), the emitter's
   planner and poster (`rotary_flow_emit/lead.rs`, on the emitter both kinds
   use) and the driver (`rotary_lead_drive::Leads`: open / link / retract /
   exit / pass, with band-less pass names) take no Rotary Flow type. Part 2
   wires Guided's `OneWay` / `BothWays` links and its Spiral end fallback to
   the same driver and adds the field to its params, file, MCP and page.
   Guided passes `RotaryLead::None` until then.

8. **Delivered in two PRs (the 1000-line limit).** This PR is the motion
   kernel: the lead law, the emitter's planner, the driver, the Rotary Flow
   wiring, the kernel door and their tests; the operation passes
   `RotaryLead::None`, so no program changes. The next PR plumbs the field
   through the operation (`OpParams::RotaryFlow::pass_lead`), the file key,
   the edit stamp, the command and loader doors, MCP, the page row and the
   user guide, as items 5 and 6 say. Rotary Guided (part 2) follows.

**Why**

The issue asks for the 2D names and radius semantics; the 2D tangential lead
is the half circle, and its "start moving parallel to the path" law gives a
clean rotary approach: the plunge to the circle's top runs nearly along the
radial over the pass start, so the index and the plunge keep today's shape.
Proving each lead before it is posted keeps the Prime Directive: a lead can
fall back, but it can never turn a good program into a refused one.

**Dropped**

- A quarter circle (the 2D `Arc` law): it starts moving into the part,
  and its start stands only `radius` off the pass - it does not match the
  `Tangential` name.
- Posting the circle as one G2/G3: its plane is the pass's own, not XY/XZ/YZ,
  so it is chorded at the pass's chord budget, like the passes.
- Index to the radial over the circle's top and plunge along it: the pose
  would turn on the first chord of the lead.
- Refusing the program when a lead fails its proof: the issue asks for the
  fallback with a note.

**Cost of a change later**

A quarter-circle or linear kind is one more `RotaryLead` arm, one more
`half_circle`-like law and one more file tag (additive). Changing the plane
or the pose law changes only lead-on programs; lead-off programs never read
the module.
