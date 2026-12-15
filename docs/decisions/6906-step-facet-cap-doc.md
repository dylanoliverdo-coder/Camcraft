## #6906 - A plan past the kernel facet cap: the doc and the refusal say so

**Decided.**

1. Route 1 of the issue is taken: the module doc of
   `crates/geometry/src/step.rs` now says that the coarser re-mesh covers a
   model that meshes and together passes the facet budget, and that a plan
   already past the kernel's own facet cap (`MAX_MACHINING_TRIANGLES`) is
   refused by name at the chord the cap allows and is never coarsened. The
   doc of `crates/app/src/geometry/import/step.rs` says the same.
2. The refusal itself is corrected, because the doc was not the only defect.
   `MeshRefusal::TooLarge` fell into the catch-all `_ => ADVICE` arm of
   `step/refusal.rs`, so a mesher limit was reported to the user as
   "re-export the model": advice for a file that was read fine. It now has
   its own arm, `FACET_CAP`, which says the bound is the mesher's and not a
   fault in the file.
3. `FACET_CAP` names no triangle count and offers no chord. The refusal text
   already carries both counts (the plan and the cap) from the kernel's own
   `Display`, and the importer has no user-facing chord to raise - the chord
   cap is a fixed promise (`CHORD_CAP`, #689/#864). The way past the cap that
   actually exists is fewer triangles, so the advice is to split the model
   into bodies or to import an STL.
4. One test pins it: `a_plan_past_the_facet_cap_is_said_as_a_limit_of_the_mesher`
   in `step/refusal.rs`, on the reading of #4200 (a 31M-triangle plan against
   the 30M cap). It is red without the arm. No fixture is needed, so the test
   runs in milliseconds.

**Why.**

The refusal is safe today - it is named, not silent (Prime Directive), and
this change keeps it named; it gates nothing differently. What was wrong is
that a user with a heavy model was told their file was at fault and sent to
re-export it, and the module doc promised a re-mesh that cannot run on this
path. Both are fixed with words, no behaviour change, no kernel change.

**Considered and dropped.**

- Route 2 of the issue (retry a `TooLarge` refusal at a coarser chord) is
  **not** taken. It hands out reduced fidelity by rule, which is the
  fidelity-law family of #864/#2976/#689, and the issue states that it is
  not a worker's call. It is also expensive on this path: each retry
  re-plans the solid and is charged the 235-254 s of #4200, up to
  `COARSEN_TRIES`, with the multi-gigabyte plan materialised each pass - and
  `TooLarge` is raised only after `redivide`, so the cost is paid before the
  refusal is seen. That work needs a maintainer decision and its own issue.
- Lowering `MAX_MACHINING_TRIANGLES` in a test to reach the cap end to end
  was dropped: the constant is used directly at its one refusal site, there
  is no seam, and no STEP fixture in `testdata/models/` plans past 30M
  triangles.
- Rewording the sibling app-side `ADVICE` users (`mesh_open.rs`,
  `model_fidelity.rs`) was dropped as out of scope: those refusals are not
  cap refusals and their advice is accurate for their own cause.

**Cost to change later.** Small: the wording lives in one constant and one
match arm. If route 2 is later approved, the arm stays correct (the plan is
still past the cap at the chord tried) and the doc sentence is the line to
revisit, together with the decision that a cap refusal may coarsen.
