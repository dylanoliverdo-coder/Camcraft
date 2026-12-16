## #5371 - Do not touch on a 2D Chamfer: judged and refused, with the cone read as a cone

The issue asks that a 2D Chamfer keeps the whole tool clear of each
protected face and edge by the clearance, and that it is refused or marked
incomplete when it cannot. It leaves open how the chamfer keeps clear and
what "clear" means for a cone that lies on the part by design.

**What was decided**

- **The ride is judged, never moved.** A 2D Chamfer is judged as a Trace
  and a Slot are (`judged_here` in `operation/generate.rs`, then
  `avoid::protect_path`): after fixture routing, upright rapid links rise
  over the protected items, and then every move (cuts, plunges, leads,
  links, rapids) is read against the whole tool. Any remaining contact
  inside the clearance refuses the operation and names the item
  (`2D Chamfer: violates 'Do not touch' <item> at move N (...)`). A refused
  operation has no path, so nothing posts. Closed loops, open runs and
  sketch plans all leave the chamfer arm before this point, so one law
  covers the three.
- **"Clear" is the 3D distance to the real cone.** The tool that the check
  sweeps is `Cutter::of(&tool).with_body(..)`: for the sharp taper that
  the chamfer door admits, a point cone of the tool's included angle up to
  the tool radius, then the flutes at the tool radius, then the shank and
  the holder (or the modelled body). The cone is not replaced by the
  cylinder around it. The standoff is the 3D Euclidean distance, at least
  the clearance. A 2D Chamfer has no stock to leave, so nothing is added.
- **A face of the chamfered edge cannot be protected.** The cone cuts into
  the top face and the wall of the edge by the chamfer width. A protected
  item that is one of them is inside the clearance on the first cut, and
  the operation is refused naming it. No exception is made for it.
- **The area stays empty.** The Boundary settings still do not apply to a
  2D Chamfer (`area_unsupported`). The Geometry tab shows the note and the
  Do not touch rows only, and a retype to 2D Chamfer keeps only the
  protected items, as for a Slot (#5370).

**Why**

- The cone's ride is the picked edge: the tip stands at a fixed offset
  from the wall and a fixed depth under the top plane. A ride moved away
  from a protected item cuts a different chamfer or none. A wrong chamfer
  that posts is worse than a refusal (Prime Directive).
- The enclosing cylinder reaches the tool radius at the tip. On a chamfer
  the tip stands at the wall under the edge, so that cylinder is inside
  the part on every cut, and it would refuse an item that the cone passes
  with room. The sharp cone is exact: the operation doors refuse a flat or
  a ball tip by name (`taper::is_unread_tip`), so no tool that is wider
  than the swept cone reaches the check.
- The maintainer's words in #2055: "the calculation should avoid to gouge
  them at all costs". A refusal with the item named meets them. A silent
  change of the chamfer does not.

**Considered and dropped**

- **Trim the ride around the item and mark the operation incomplete.** The
  issue permits it. It needs a keep-out plan in the chamfer kernel
  (`crates/motion/src`, the safety floor) for closed loops, open runs and
  sketch plans, with new lead and link laws at each cut end. The user gets
  a part with some edges not chamfered, and must read a note to know which.
  With the refusal, the user picks the edges that can be cut (open chains)
  and gets exactly those. Dropped for this issue. It can be added later
  without a change to the refusal law: a trimmed ride is still judged here.
- **The enclosing cylinder as a safe over-report.** Simple, and it can only
  refuse too much. Dropped: it refuses every protected item within one tool
  radius of the chamfered wall at any height, also far under the cone.
- **An exception for the faces of the chamfered edge.** Dropped: a
  protected face that the operation cuts is a contradiction in the job. The
  refusal names the face, and the user removes it from one of the two
  lists.

**Cost to change later**

Low. The law is one arm of `judged_here` and the kind's entry in
`do_not_touch_applies`. A later trim law replaces neither: it runs in the
chamfer arm before the judge. The pins in
`crates/app/tests/do_not_touch/chamfer.rs` hold the refusal text, the cone
reading and the unprotected toolpath (a digest); a trim law changes the
"cannot keep clear" pins only.
