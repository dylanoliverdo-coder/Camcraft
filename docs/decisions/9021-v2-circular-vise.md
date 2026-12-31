## #9021 - V2 Circular reads a vise mesh before its box

**Decided.**

- When a fixture box stands in the reach of the V2 Circular or V2 Bore tool, a
  closed mesh of the same name may prove one upright band about the hole axis,
  as wide as the hole, from the tip up to the clearance plane. The proof is the
  mesh law already used on a move: `band_meets` is false and `contains` is
  false (ambiguity reads as inside). That box then does not count.
- No mesh, an open mesh, a band that meets the steel, or a band inside the
  solid: the box stays, and the refusal text is the one the box check already
  prints.
- One band as wide as the hole does not see a holder, wider than the hole, that
  meets a jaw above the hole. The post-path mesh law still judges the moves.
  V2 stays off by default and posting stays held. A job of this kind was refused
  before; now it gives a path with `FixtureHit` warnings. One test for Circular
  and one for Bore pin this.
- This lets pass a hole between vise jaws that the box check refused. A through
  hole whose tip meets the bed stays refused, because that band is not proved
  clear. The machine table often has no mesh, so its box stays.
- **Not chosen:** keep refusing every box (the jobs in the issue stay
  unplanned). Judge every band of the tool against the mesh (larger than the
  issue asks, and the holder-over-the-jaw case stays with the post-path law).

No new crate edge: `camcraft-motion` already depends on `camcraft-sim`.
