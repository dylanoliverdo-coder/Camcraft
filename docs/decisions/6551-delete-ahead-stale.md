## #6551 - A delete ahead in the program makes a later op stale only when the op ahead cut

**Decided.** The rest digest (`rest::prior_digest`, `rest/ahead.rs`
`digest_of`) now contains only the operations ahead that cut. An operation
ahead that never generated, failed, has an empty path or uses a probe,
torch, electrode or wire tool contributes nothing. When no operation ahead
cut, the digest is `None`, which is the same as for the first operation.
A cutting operation ahead writes the same bytes as before. Thus a stamp
whose chain has only cutting operations does not change.

**Why.** Every reader of the chain ahead (the rest mask, the drill laws,
the pilot and turned credits, the carried body, `prior_stale`) filters on
`cut`. The name and kind of an operation that cut nothing were inert
data in the stamp. Deleting such an operation made every later unposed
operation read Stale, and the post refused it, although nothing that it
reads had changed. A delete of an operation ahead that cut is a real
input (verify's prior acquittal, the drill's R plane and reach, the rest
mask) and still makes the later operation stale. The post gate is not
changed.

**Dropped.**
- Remove the whole `b'R'` term for ops that are not Pocket3D or Drill:
  verify's prior acquittal and the turned credits read the program ahead
  for each unposed op (`drill_prior::reads_prior`). The term would then be
  too narrow, and a stale verdict could post. That is a gouge risk.
- Record at generation whether the verdict read the program ahead, and
  digest the chain only then: more state, more cases, and a larger change
  than this issue.

**Not changed.** In a chain across setups, an operation that cut nothing
still makes a segment for its setup (`rest/across.rs` `chain_of`). A delete
of the only such operation of a carried setup can still move the carry
term. That is the safe side (stale, never a silent post).

**Cost to change.** A saved job with an operation ahead that cut nothing
(for example a probe ahead of milling ops) has a different stamp for the
later unposed ops. Those ops read Stale one time after the update and
need one regeneration. That is the safe direction. Two shipped catalog
projects had such a chain and are restamped in this PR (the stamp line
only): `edm/sinker` "Side burn +X" (behind the electrode's "Rough burn")
and `probing/probe-face` "Face1" (behind "Probe1"). A probe load of every
shipped project on main and on this branch found no other op whose status
changed. To go back, restore the two removed branches in `digest_of` and
`prior_digest`, and the two stamps.
