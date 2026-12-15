## #987 - Thread form model and the Whitworth depth law (slice 1)

**Decided.**

1. A thread mill states its form in a new field, `Tool::thread_form`
   (`camcraft_tools::thread_form::ThreadForm`: `Iso60`, `Whitworth55`).
   The flank angle alone does not name a form: two standards can share an
   angle (ISO metric and NPT at 60 degrees, Whitworth and BSPT at 55).
2. The form door (`thread_mill::form_refusal`) passes a mill only when
   `tip_angle` agrees with the angle of the stated form. A 55-degree
   record that states no form reads as the ISO form and stays refused, as
   before this change. The message names the form to state.
3. The depth law of the Whitworth form is `0.640327 x pitch`, for a hole
   and for a boss. The source is the public Whitworth profile (BS 84,
   ISO 228-1): triangle height `H = 0.960491 x pitch`, with one sixth of
   `H` rounded away at the crest and at the root.
4. Each reading takes the depth from the form: the ride
   (`ThreadParams::depth`), the operation door, the bore grant
   (`thread_rims::thread_bores`), the root cutter, the simulated radius
   (`thread_op::sim_radius`, `tool_law::cutting_radius`), the tool sanity
   law and the drawn teeth.
5. A tap keeps the ISO depth in `tool_law::cutting_radius`, also when its
   record states a different form. No tap of a different form is cut.
6. The file key `thread_form` is additive, with no project version step.
   It is written only for a form that is not `iso60`. A missing key reads
   as `iso60`. A word that has no depth law does not read: the reader
   names the two words that it accepts. An MCP `edit_tool` patch that
   states `"thread_form": "iso60"` is accepted and written as absent, as
   `"cutter_hand": "right"` is.
7. The tool stamp digests one byte for the form, only for a form that is
   not `iso60`. No stamp of an ISO mill moves.
8. `ThreadForm` is in `camcraft-tools`. `camcraft-motion` already depends
   on that crate and re-exports the type. No new dependency edge.
9. This pull request adds no form row to the tool editor. The editor
   carries the form of a tool through an edit without a change. A
   Whitworth mill comes from the tool JSON (project file, tool library,
   the MCP tool definition) or from a catalog asset.

**Why.**

- A wrong depth is a gouge or a thread that does not fit. One law for
  each form, read by each check, keeps the ride and the gouge readings in
  agreement.
- The lead-arc law became tighter with the form: a tooth that is `dz`
  off the helix must be `dz / tan(half angle)` out of the groove
  (`1.921 x dz` at 55 degrees, `1.732 x dz` at 60 degrees). The test
  `the_teeth_never_leave_the_thread_form_on_the_lead_arcs` now runs for
  the two forms with that factor.
- A build before this change reads a Whitworth mill as a 55-degree ISO
  record and refuses its Thread operation by name. Thus the additive key
  is safe without a version step.
- A stamp byte only for a form that is not the default follows the
  `tip_form` digest (#3368). The cached paths of the example catalog stay
  valid.

**Dropped.**

- A form read from `tip_angle` alone. It cannot tell a parallel thread
  from a taper pipe thread of the same angle (slice 5 of #987).
- A project version step for the key. It gives no more safety than the
  refusal by an older build.
- A form row in the tool editor and a form-aware infeed hint on the
  Thread page. These are UI work with screenshots. The hint of the Thread
  page still shows the ISO numbers for a Whitworth mill.
- Trapezoidal, ACME and taper pipe forms, pitch entry in threads per
  inch, and catalog tools of the new form (slices 2 to 6 of #987).

**A reading that is new, with its cause.**

- In that test, the lead-in of a hole is on the helix within `2e-6` mm
  for the ISO form (not changed) and within `5e-6` mm for the Whitworth
  form. The measured value is `2.7e-6` mm. The cause is the micron
  lattice of the path: the Whitworth pass radius `2.240122625` is written
  as `2.240123`. Near the axis (0.09 mm from it) that half micron turns
  the angle. The tooth is 2.15 mm out of the groove at that point.

**The lead-arc law at a long lead (review of head 58b756307).**

- Found: a boss thread with several starts has a long lead for the same
  groove. The review measured a Whitworth thread (pitch 3, 8 starts, a
  2.75 mm boss radius, a 6 mm mill) that the generator posted with its
  lead arcs 0.074 mm short of the form at a final-pass midpoint.
- Chosen: a refusal by name, not a new lead. `machining2d::
  boss_lead_refusal` (module `thread_lead_law`) evaluates the quarter lead
  arc beside a boss for each pass radius of the ride. At each sampled arc
  angle the tooth must have backed out radially by `lag / tan(half the
  form angle)`, where `lag` is its axial error off the helix, unless it
  has backed out by the pass depth (its crest is then outside the boss's
  major circle). `ThreadParams::validate` and the app door
  (`thread_op::door`, asked at create and edit) call the same function,
  so they refuse with the same words. The message names the lead, the
  starts, the pitch, the shortfall, the form and the boss, and says to cut
  fewer starts. A hole is not judged: its lead-in leaves the axis on the
  helix itself.
- Why: it is the smallest correct change. A new lead construction (a
  shorter arc, or a lead arc of another radius) moves every boss thread's
  posted moves and their goldens, and needs its own clearance proof.
- The law is the form's, so it holds for the ISO form too. On the
  review's boss the ISO form now takes 7 starts and refuses 8 (measured
  0.077 mm short on the posted path before this change); the Whitworth
  form takes 6 and refuses 7 and 8 (0.096 mm and more). The pins are in
  `machining2d/thread_lead_tests.rs` (both forms, each allowed start
  count, both hands, climb and conventional) and in
  `operation/thread_form_tests.rs` (the door at the same boundary, in the
  kernel's words).
- Dropped: the reviewer's midpoint-only check as the law. A point near
  the end of the arc can be shorter than the midpoint, so the law samples
  the whole arc (400 angles). Dropped also: a law without the depth cap.
  It refuses leads whose teeth are already outside the boss at that point.

**Cost to change later.** Low. A new form is one variant with its angle,
depth law, word and stamp byte. A change of a word of the file key needs
a reader for the old word.
