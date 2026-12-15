## #6538 - Face keeps the Lift default over holes; the refusal names the one setting

**Decided.** The Face holes law stays `Lift` by default. The narrow-strip
refusal now says what to do for holes that no earlier operation has cut
yet: set the holes law to `through` (UI: Holes, "Cut straight through").
The path is unchanged for every input, so no stamp moves.

**Why.** `Lift` is documented as safe for a bore and a boss alike. A hole
loop in the face region cannot tell an uncut bore from a boss that must
stay, so a default of `Through` could cut a boss down. The user knows if
the holes are uncut; the refusal now tells them the exact action.

**Dropped.** Flipping the default to `Through` when material stands in the
holes (unsafe for a boss; also changes saved jobs). A structured one-click
fix in the UI (needs a new action channel for generate errors; larger than
this issue). Not exercised: Face does not read the in-process stock; a hole
drilled by an earlier operation is still seen as a model hole.

**Cost to change.** Small: the default is `FaceHoles::default()`; a
one-click button needs a fix-action field on the refusal.
