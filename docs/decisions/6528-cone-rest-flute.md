## #6528 - Cone finish fixture: the flute reaches the full stock depth

**Decided:** `cone_rest_hits_the_scallop_budget_not_past_it` (motion
`finish3d`, heavy lane) verifies with a fixture tool whose flute is 25 mm
(new helper `verify_finish_flute`), and pins that the shared 10 mm fixture
tool is still convicted on the stock only (`ShankHit { part: false }`).
The verifier (kerf law (c4), `kerf_reach`) is not changed.

**Why:** two independent hand-geometry checks on #6528 agree that the
hits are real. With `stock: None` and `stock_top_z` 20 the declared stock
is the r 20 x h 20 silhouette prism. A finishing waterline cuts only the
annulus of its own level, so at a level z0 < 10 the outer part of the
shank disc stands in columns that are still at 20 > z0 + 10. The shank is
at least 10 mm clear of the cone itself. A flute of 20 mm or more has no
such level; 25 gives margin.

**Dropped:** a rest stock equal to the part (a finish after a rough):
it changes what the test measures (laws (c)/(d) against remaining
material) more than the tool does. A 25 mm flute in the shared
`verify_finish` fixture: it would weaken the shank check of the 15 other
tests that use it.

**Cost to change later:** one test file; no production code.
