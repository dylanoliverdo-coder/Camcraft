## #6546 - 2D Chamfer on a reduced-fidelity STEP: keep the refusal, name the right action

**Decided.** The refusal stays. Only its advice changes. When the coarse
chord was set by the tolerance that the STEP file states (`file_tolerance`,
general cause), the refusal names one action: export the file again with a
tighter tolerance. It says that a larger facet budget does not raise a
tolerance that the file states. Other causes keep their own advice.

**Where it is decided.** `operation::fidelity_law::excess_aware` returns false
for the cone rides (2D Chamfer, Deburr) and the engrave rides.
`model_fidelity::op_problem` turns that into the refusal. The promise cap is
0.005 mm (`step::CHORD_CAP`); a model is refused for these kinds above it.

**The plate, measured.** The public plate STEP imports with chord 0.02 mm and
`file_tolerance` true: it states a 0.010 mm tolerance and its edges sit up to
0.016 mm off their surfaces, so the importer reads it at twice the stated
tolerance, capped at 0.02 mm (`loose_chord_mm`). The refusal shows the 0.020 mm chord. The 0.025 mm of the run report is the
true-surface bound that the program header states (chord plus the 0.005 mm
mesh allowance). So the facet budget is no lever for the plate.
The named target is a chord of 0.005 mm or less, which is the cap. This was
not shown end to end: no tighter plate export was imported.

**Why not verify the chamfer within the model tolerance.** The chamfer ride
is the mesh edge by construction. No verify law holds it to a tolerance
against the model, so the cut can stand off the true edge by the mesh chord
error, which no reading of that mesh can bound. A depth and width above the
tolerance does not change that. Deburr also finds its edges by facet bend,
which a coarse mesh makes false. To post such a cut, the project needs a
stated ride accuracy: a new promise of the maintainer (#1053), not a
tightened one. A silent pass would be a verification-floor breach.

**Dropped.** A "post with a note" arm for large chamfers (new promise, safety
floor). A new `CoarseCause` variant for the file tolerance (changes the saved
project; the existing `file_tolerance` flag is enough). Changing `TOO_COARSE`
(the non-ride kinds) and the vouch text: left on purpose, they are shared
constants with many pins; the model note (MCP facts) does use the new rule.

**Cost to change.** Low for the text. A ride accuracy promise would need its
own issue, a law and a gate.
