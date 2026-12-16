## #7036 - An unjudged finish envelope is named, not read as a gouge

**Decided.** When the envelope law (`sim/src/verify/finish.rs`) cannot judge
a path - no model, no finish tolerance, or a scan that refuses (a model too
dense for the gouge scan's work budget, a lattice too large, a non-finite
input) - it reports the new `Warning::EnvelopeUnjudged { at, why }` at the
first cutting move. The text is "finish envelope NOT JUDGED from move N:
<reason> - no gouge or rest was measured". Before, the same cases reported
`Warning::Gouge`, "move N cuts past the finish surface". The new kind holds
the post (it is not in the advisory list of `blocks_post`), is classed
"Unjudged" in the issues card, is kind `envelope_unjudged` in MCP findings,
and locates no move (like `RestUnjudged`).

**Why.** A trial job showed "move 2 cuts past the finish surface" on a
Parallel finish whose move 2 does not touch the model. Move 2 was the first
cut, which is where only the could-not-judge branch reports. The user read a
gouge that nothing measured. The Prime Directive asks for a visible refusal
with a diagnostic; a false gouge is a wrong diagnostic.

**Dropped.**
- Keep `Warning::Gouge` and only change its text: the gouge kind is also
  used for measured gouges, and MCP clients and the NC-sim checks read its
  kind as a gouge.
- Carry the scan's error text in the warning: `Warning` is `Copy` and a
  file format; a four-value reason enum keeps both. The fourth value, `Unjudgeable`, covers the flat and bull-nose scan when a move is an arc, tilted or non-finite, or the cutter has no atoms.
- Split the scan refusal into "budget" and "invalid input": the scan returns
  one error type with a text; matching that text is fragile.
- Raise the gouge scan's budget so large models are judged: a separate
  change with its own cost; this one only makes the refusal honest.

**Cost to change later.** The variant name and the `why` values are part of
the cached-path file format (`OperationDto.cache`); a rename needs a
migration. A cached path from before this change keeps its old `gouge`
warning until it is generated again, which still holds the post.
